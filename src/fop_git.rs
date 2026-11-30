//! Git repository operations for FOP

use owo_colors::OwoColorize;
use regex::Regex;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use crate::fop_sort::SORT_CHANGES;
use std::sync::LazyLock;
use rustyline::DefaultEditor;

/// Read a line with arrow key support and editing
fn read_input(prompt: &str, history: &[String]) -> String {
    match DefaultEditor::new() {
        Ok(mut rl) => {
            // Skip history loop if empty
            if history.is_empty() {
                return rl.readline(prompt).map(|s| s.trim().to_string()).unwrap_or_default();
            }
            // Add history items in reverse so most recent is first on up-arrow
            for item in history.iter().rev() {
                let _ = rl.add_history_entry(item);
            }
            match rl.readline(prompt) {
            Ok(line) => line.trim().to_string(),
            Err(_) => String::new(),
            }
        }
        Err(_) => {
            // Fallback to basic input
            print!("{}", prompt);
            io::stdout().flush().ok();
            let mut input = String::new();
            io::stdin().read_line(&mut input).ok();
            input.trim().to_string()
        }
    }
}

/// Format changes for PR body
pub fn format_pr_changes() -> String {
    const MAX_ITEMS: usize = crate::fop_sort::PR_CHANGES_SHOWN; // Limit to avoid huge PR bodies
    const MAX_BODY_LEN: usize = 1700;  // Leave room for base URL
    use std::fmt::Write as _;
    
    if let Ok(changes) = SORT_CHANGES.lock() {
        // Estimate capacity: ~100 chars per item
        let estimated = (changes.typos_fixed.len() 
            + changes.domains_combined.len()
            + changes.has_text_merged.len()
            + changes.domains_covered.len()
            + changes.duplicates_removed.len()) * 100;
        let mut body = String::with_capacity(estimated.min(8000));

        if !changes.typos_fixed.is_empty() {
            body.push_str("## Typos Fixed\n\n");
            for (before, after, reason) in changes.typos_fixed.iter().take(MAX_ITEMS) {
                let _ = writeln!(body, "- `{}` -> `{}` ({})", before, after, reason);
            }
            if changes.typos_fixed.len() > MAX_ITEMS {
                let _ = writeln!(body, "- ... and {} more", changes.typos_fixed.len() - MAX_ITEMS);
            }
            body.push('\n');
        }
        if !changes.domains_combined.is_empty() {
            body.push_str("## Domains Combined\n\n");
            // A merge draws in as many rules as share its selector, and one
            // of easylist's bigger groups runs to fifty: printed whole, a
            // single entry filled the body's 1700 characters by itself and
            // every merge after it was cut off. The rules past the first few
            // are counted instead -- the entry still stands for the whole
            // merge, which is what the tally below counts it as.
            const MAX_RULES_SHOWN: usize = 6;
            for (originals, combined) in changes.domains_combined.iter().take(MAX_ITEMS) {
                let head = originals
                    .iter()
                    .take(MAX_RULES_SHOWN)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("` + `");
                match originals.len().checked_sub(MAX_RULES_SHOWN) {
                    Some(rest) if rest > 0 => {
                        let _ = writeln!(body, "- `{}` and {} more -> `{}`", head, rest, combined);
                    }
                    _ => {
                        let _ = writeln!(body, "- `{}` -> `{}`", head, combined);
                    }
                }
            }
            // Only the listed merges are kept, and the count is of rules
            // merged away -- a group of five counting four. So what is left to
            // report is that count less the rules the listed groups account
            // for, not the number of entries printed, which would mix a count
            // of groups into a count of rules.
            let shown: usize = changes
                .domains_combined
                .iter()
                .take(MAX_ITEMS)
                .map(|(originals, _)| originals.len().saturating_sub(1))
                .sum();
            if changes.domains_combined_count > shown {
                let _ = writeln!(body, "- ... and {} more", changes.domains_combined_count - shown);
            }
            body.push('\n');
        }
        
        if !changes.has_text_merged.is_empty() {
            body.push_str("## :has-text() Merged\n\n");
            for (originals, merged) in changes.has_text_merged.iter().take(MAX_ITEMS) {
                let _ = writeln!(body, "- {} rules -> `{}`", originals.len(), merged);
            }
            if changes.has_text_merged.len() > MAX_ITEMS {
                let _ = writeln!(body, "- ... and {} more", changes.has_text_merged.len() - MAX_ITEMS);
            }
            body.push('\n');
        }
        
        if !changes.domains_covered.is_empty() {
            body.push_str("## Subdomains Dropped\n\n");
            for (dropped, cover) in changes.domains_covered.iter().take(MAX_ITEMS) {
                let _ = writeln!(body, "- `{}` covered by `{}`", dropped, cover);
            }
            // Only the listed drops are kept; the count covers them all
            let shown = changes.domains_covered.len().min(MAX_ITEMS);
            if changes.domains_covered_count > shown {
                let _ = writeln!(body, "- ... and {} more", changes.domains_covered_count - shown);
            }
            body.push('\n');
        }

        if !changes.duplicates_removed.is_empty() {
            body.push_str("## Duplicates Removed\n\n");
            for dup in changes.duplicates_removed.iter().take(MAX_ITEMS) {
                let _ = writeln!(body, "- `{}`", dup);
            }
            if changes.duplicates_removed.len() > MAX_ITEMS {
                let _ = writeln!(body, "- ... and {} more", changes.duplicates_removed.len() - MAX_ITEMS);
            }
            body.push('\n');
        }

        // Truncate if too long for URL
        if body.len() > MAX_BODY_LEN {
            // `truncate` takes a byte index and panics unless it falls on a
            // character boundary. A rule's domains or selector may be in
            // Cyrillic, Hebrew or CJK -- easylist and AdGuard's lists carry
            // plenty -- so the cut can land inside one, and the panic comes
            // while this call holds the change lock, leaving it poisoned for
            // everything that reads it afterwards. Step back to a boundary.
            let mut cut = MAX_BODY_LEN;
            while cut > 0 && !body.is_char_boundary(cut) {
                cut -= 1;
            }
            body.truncate(cut);
            body.push_str("\n\n... (truncated)\n");
        }
        
        return body;
    }


        
    
    String::new()
}

/// Check if banned domains were found and abort if so
pub fn check_banned_domains(no_color: bool, auto_remove: bool, base_cmd: &[String], ci_mode: bool) -> bool {
    let banned_found = if let Ok(mut changes) = SORT_CHANGES.lock() {
        std::mem::take(&mut changes.banned_domains_found)
    } else {
        Vec::new()
    };
    
    if banned_found.is_empty() {
        return true; // No banned domains, OK to continue
    }
    
    println!("\n{} banned domain(s) found in new additions:", banned_found.len());
    for (domain, rule, file) in &banned_found {
        if no_color {
            println!("  {} in: {} ({})", domain, rule, file);
        } else {
            println!("  {} in: {} ({})", domain.red(), rule, file);
        }
    }

    if auto_remove {
        // Remove banned lines from files and commit
        if remove_banned_lines(&banned_found, base_cmd) {
            println!("\nBanned domains removed and committed.");
            return true; // Continue (removal committed)
        } else {
            println!("\nFailed to remove banned domains.");
            return false;
        }
    }

    // In CI mode, exit with error code
    if ci_mode {
        std::process::exit(1);
    }

    println!("\nCommit aborted. Run 'git checkout .' to restore, remove banned domains, and try again.");

    false // Block commit
}
/// Remove banned lines from files and commit
fn remove_banned_lines(banned: &[(String, String, String)], base_cmd: &[String]) -> bool {
    use std::collections::HashMap;
    use std::collections::HashSet;
    use std::fs;
    
    // Group by file
    let mut files_to_fix: HashMap<String, HashSet<String>> = HashMap::new();
    for (_, rule, file) in banned {
        files_to_fix.entry(file.clone()).or_default().insert(rule.clone());
    }
    
    // Process each file
    for (file, rules_to_remove) in &files_to_fix {
        let path = std::path::Path::new(file);
        if !path.exists() {
            eprintln!("File not found: {}", file);
            continue;
        }
        
        let content = match fs::read_to_string(path) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("Error reading {}: {}", file, e);
                continue;
            }
        };
        
        // Filter out banned lines
        let mut new_content = String::with_capacity(content.len());
        for line in content.lines() {
            if !rules_to_remove.contains(line) {
                new_content.push_str(line);
                new_content.push('\n');
            }
        }
        
        // Write back
        if let Err(e) = fs::write(path, new_content) {
            eprintln!("Error writing {}: {}", file, e);
            return false;
        }
        
        // Stage the file
        let _ = Command::new(&base_cmd[0])
            .args(&base_cmd[1..])
            .args(["add", file])
            .output();
    }
    
    // Commit the removal
    let removed_count = banned.len();
    let commit_msg = format!("Remove {} banned domain(s)", removed_count);
    
    let status = Command::new(&base_cmd[0])
        .args(&base_cmd[1..])
        .args(["commit", "-m", &commit_msg])
        .status();
    
    matches!(status, Ok(s) if s.success())
}

// =============================================================================
// Repository Definition
// =============================================================================

#[derive(Clone)]
pub struct RepoDefinition {
    pub name: &'static str,
    pub directory: &'static str,
    pub location_option: &'static str,
    pub repo_directory_option: Option<&'static str>,
    pub check_changes: &'static [&'static str],
    pub difference: &'static [&'static str],
    pub commit: &'static [&'static str],
    /// The commit form that takes an explicit pathspec. Used with `-- <paths>`
    /// so only the files FOP manages are committed; `commit` above sweeps the
    /// whole tree and stays as the `--commit-all` fallback.
    pub commit_scoped: &'static [&'static str],
    pub fetch: &'static [&'static str],
    pub rebase: &'static [&'static str],
    pub upstream: &'static str,
    pub push: &'static [&'static str],
}

pub const GIT: RepoDefinition = RepoDefinition {
    name: "git",
    directory: ".git",
    location_option: "--work-tree=",
    repo_directory_option: Some("--git-dir="),
    check_changes: &["status", "-s", "--untracked-files=no"],
    difference: &["diff"],
    commit: &["commit", "-a", "-m"],
    commit_scoped: &["commit", "-m"],
    fetch: &["fetch"],
    rebase: &["rebase"],
    upstream: "@{upstream}",
    push: &["push"],
};

pub const REPO_TYPES: &[RepoDefinition] = &[GIT];

// =============================================================================
// Commit Message Validation
// =============================================================================

static COMMIT_PATTERN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(A|M|P):\s((\(.+\))\s)?(.+)$").unwrap());

// `(?i-u:...)` scopes case-insensitivity to the scheme and disables Unicode
// case folding, so `HTTPS://` matches but `httpſ://` (U+017F) does not.
static URL_PATTERN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i-u:https?://)[^\s]+").unwrap());

/// Same as `URL_PATTERN` plus an alternative for bare hostnames (no scheme).
/// The bare alternative requires at least one dot and a 2+ letter final
/// label so version numbers like `1.2.3` won't match.
static URL_OR_BARE_PATTERN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i-u:https?://)[^\s]+|\b(?:[a-zA-Z0-9-]+\.)+[a-zA-Z]{2,}\b").unwrap()
});

/// Mask host dots inside any http(s) URL found in `msg` per `level`:
///   1 = `[.]`, 2 = `(.)`, 3 = space, 4 = preserve subdomain dot (mask only
///   eTLD+1), 5 = U+2024 ONE DOT LEADER. Any other value (including 0) falls
///   through to level 1. Hosts in `MASK_EXEMPT_HOSTS` (github.com, gitlab.com,
///   codeberg.org) and their subdomains are exempt.
///
/// When `mask_bare` is true, also match bare hostnames (no scheme) that look
/// like a real domain — at least one dot and a 2+ letter final label. Trades
/// completeness for false positives (filenames like `config.toml` will match).
#[allow(dead_code)]
pub fn mask_urls_in_message(msg: &str, level: u8, mask_bare: bool) -> std::borrow::Cow<'_, str> {
    mask_urls_in_message_ext(msg, level, mask_bare, &[])
}

/// Same as `mask_urls_in_message`, plus a user-supplied list of extra exempt
/// hosts (lowercased apex names). Each entry exempts the apex itself and any
/// subdomain — same dot-boundary rule as `MASK_EXEMPT_HOSTS`.
pub fn mask_urls_in_message_ext<'a>(
    msg: &'a str,
    level: u8,
    mask_bare: bool,
    extra_exempt: &[String],
) -> std::borrow::Cow<'a, str> {
    let pattern: &Regex = if mask_bare { &URL_OR_BARE_PATTERN } else { &URL_PATTERN };
    let mut had_match = false;
    let mut any_masked = false;
    let mut result = String::with_capacity(msg.len() + 16);
    let mut last_end = 0;
    for m in pattern.find_iter(msg) {
        had_match = true;
        result.push_str(&msg[last_end..m.start()]);
        // Trim trailing sentence punctuation that the greedy match swallowed.
        let raw = m.as_str();
        let trimmed = raw.trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']']);
        // Compare bytes, not `&str` slices: with `(?i)` folding out of the
        // bare-hostname pattern a match still can't start mid-character, but
        // byte comparison makes that independent of the regex's flags.
        let tb = trimmed.as_bytes();
        let has_scheme = tb.len() >= 7
            && (tb[..7].eq_ignore_ascii_case(b"http://")
                || (tb.len() >= 8 && tb[..8].eq_ignore_ascii_case(b"https://")));
        if is_excluded_host(trimmed, extra_exempt) {
            result.push_str(raw);
        } else if has_scheme {
            // Mask only the host portion; leave path/query/fragment intact.
            let scheme_len = trimmed
                .find("://")
                .map(|i| i + 3)
                .unwrap_or(0);
            let after_scheme = &trimmed[scheme_len..];
            let host_end_rel = after_scheme
                .find(['/', '?', '#'])
                .unwrap_or(after_scheme.len());
            let host = &after_scheme[..host_end_rel];
            let rest = &trimmed[scheme_len + host_end_rel..];
            result.push_str(&trimmed[..scheme_len]);
            result.push_str(&mask_host(host, level));
            result.push_str(rest);
            // Trailing punctuation we trimmed earlier
            result.push_str(&raw[trimmed.len()..]);
            any_masked = true;
        } else {
            // Bare hostname — the entire trimmed match is the host.
            result.push_str(&mask_host(trimmed, level));
            result.push_str(&raw[trimmed.len()..]);
            any_masked = true;
        }
        last_end = m.end();
    }
    if !had_match || !any_masked {
        return std::borrow::Cow::Borrowed(msg);
    }
    result.push_str(&msg[last_end..]);
    std::borrow::Cow::Owned(result)
}

/// Compound effective TLDs for which the last TWO labels form the public suffix
/// (e.g. `co.nz` in `example.co.nz`). Not exhaustive — covers the common cases
/// likely to appear in commit messages on this project. Add more if needed.
static COMPOUND_TLDS: LazyLock<ahash::AHashSet<&'static str>> = LazyLock::new(|| {
    [
        // UK
        "co.uk", "org.uk", "gov.uk", "ac.uk", "me.uk", "net.uk", "sch.uk", "ltd.uk", "plc.uk",
        // NZ
        "co.nz", "org.nz", "net.nz", "govt.nz", "ac.nz", "school.nz",
        // AU
        "com.au", "net.au", "org.au", "edu.au", "gov.au", "asn.au", "id.au",
        // JP
        "co.jp", "ne.jp", "or.jp", "ad.jp", "ac.jp", "go.jp",
        // KR
        "co.kr", "ne.kr", "or.kr", "go.kr", "ac.kr",
        // BR
        "com.br", "net.br", "org.br", "gov.br", "edu.br",
        // CN
        "com.cn", "net.cn", "org.cn", "gov.cn", "edu.cn", "ac.cn",
        // ZA
        "co.za", "org.za", "net.za",
        // IN
        "co.in", "net.in", "org.in", "gov.in",
        // MX
        "com.mx", "net.mx", "org.mx", "gob.mx",
        // SG
        "com.sg", "net.sg", "org.sg", "gov.sg",
        // AR
        "com.ar", "net.ar", "org.ar",
        // ID
        "co.id", "or.id", "go.id",
        // NG
        "com.ng", "net.ng", "org.ng", "gov.ng", "edu.ng",
        // VN
        "com.vn", "net.vn", "org.vn", "edu.vn", "gov.vn", "ac.vn",
        // HK
        "com.hk", "net.hk", "org.hk", "gov.hk", "edu.hk", "idv.hk",
        // IL
        "co.il", "net.il", "org.il", "gov.il", "ac.il", "k12.il",
        // TH
        "co.th", "net.th", "or.th", "ac.th", "go.th", "mi.th",
        // RU
        "com.ru", "net.ru", "org.ru",
        // PK
        "com.pk", "net.pk", "org.pk", "gov.pk", "edu.pk",
        // TR
        "com.tr", "net.tr", "org.tr", "edu.tr", "gov.tr", "gen.tr", "web.tr",
        // GR
        "com.gr", "net.gr", "org.gr", "edu.gr", "gov.gr",
        // EG
        "com.eg", "net.eg", "org.eg", "edu.eg", "gov.eg",
        // PH
        "com.ph", "net.ph", "org.ph", "edu.ph", "gov.ph",
        // MY
        "com.my", "net.my", "org.my", "edu.my", "gov.my",
        // SA
        "com.sa", "net.sa", "org.sa", "edu.sa", "gov.sa",
        // AE
        "co.ae", "net.ae", "org.ae", "gov.ae", "ac.ae",
        // ES
        "com.es", "nom.es", "org.es", "edu.es", "gob.es",
    ].into_iter().collect()
});

/// How many trailing labels form the eTLD for `host`. Returns 2 for known
/// compound TLDs, otherwise 1.
///
/// Matching is case-insensitive. `COMPOUND_TLDS` holds lowercase ASCII, and a
/// host is not lowercased before it gets here, so a verbatim lookup missed
/// `CO.UK` and level 4 then masked only the final dot — leaving the
/// registrable domain joined by a real dot, which is what that level exists
/// to prevent. Stays allocation-free for an already-lowercase host, which is
/// the normal case.
fn etld_label_count(host: &str) -> usize {
    // Slice the last two labels directly from `host` — no allocation.
    let last_two: &str = match host.rfind('.') {
        None => return 1,
        Some(last_dot) => match host[..last_dot].rfind('.') {
            Some(prev_dot) => &host[prev_dot + 1..],
            None => host,
        },
    };
    if !last_two.bytes().any(|b| b.is_ascii_uppercase()) {
        return if COMPOUND_TLDS.contains(last_two) { 2 } else { 1 };
    }
    // Mixed case: fold before the lookup. Only reached for a host that wasn't
    // already lowercase, and every compound TLD is ASCII.
    if COMPOUND_TLDS.contains(last_two.to_ascii_lowercase().as_str()) { 2 } else { 1 }
}

/// Mask the dots inside a single host string per the requested level.
fn mask_host(host: &str, level: u8) -> String {
    if level == 4 {
        let labels: Vec<&str> = host.split('.').collect();
        if labels.len() <= 1 {
            return host.to_string();
        }
        // eTLD+1 = the registrable label plus the eTLD.
        let block = etld_label_count(host) + 1;
        if labels.len() <= block {
            // No subdomain — every dot is inside eTLD+1, so mask them all.
            return labels.join("[.]");
        }
        let split = labels.len() - block;
        let mut out = String::with_capacity(host.len() + block * 2);
        out.push_str(&labels[..split].join("."));
        out.push('.');
        out.push_str(&labels[split..].join("[.]"));
        out
    } else {
        let replacement = match level {
            2 => "(.)",
            3 => " ",
            5 => "\u{2024}", // ONE DOT LEADER — visually identical to '.', not IDNA-mapped
            _ => "[.]",
        };
        host.replace('.', replacement)
    }
}

/// Apex domains exempt from URL masking — the host or any subdomain of one of
/// these is left clickable so PR/issue links remain auto-linked on the
/// hosting platform.
const MASK_EXEMPT_HOSTS: &[&str] = &["github.com", "gitlab.com", "codeberg.org"];

/// Returns true if the URL's host should be exempt from masking. Checks both
/// the built-in `MASK_EXEMPT_HOSTS` and the caller-supplied `extra` list.
/// Case-insensitive, no allocation.
fn is_excluded_host(url: &str, extra: &[String]) -> bool {
    let after_scheme = url.split_once("://").map(|(_, rest)| rest).unwrap_or(url);
    let host_with_port = after_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("");
    // Strip userinfo before the port: `https://git@github.com/u/r` is still
    // github.com and must stay exempt.
    let host_with_port = host_with_port.rsplit('@').next().unwrap_or("");
    let host = host_with_port.split(':').next().unwrap_or("");
    MASK_EXEMPT_HOSTS.iter().any(|apex| host_is_at_or_under(host, apex))
        || extra.iter().any(|apex| host_is_at_or_under(host, apex))
}

/// True when `host` is `apex` itself or a subdomain of it, case-insensitively.
///
/// Compares bytes rather than slicing `&str`, so a non-ASCII host (an IDN
/// remote, or an internationalised URL in a commit message) can't land an
/// index mid-character and panic.
///
/// Zero-alloc for ASCII hosts, which is every real-world git host. An IDN
/// host takes a `to_lowercase()` fallback: `eq_ignore_ascii_case` leaves
/// non-ASCII bytes unfolded, so an exempt host stored lowercased by
/// `Args::parse` would not match a differently-cased spelling of itself in
/// the commit message, and the user's exemption would be silently ignored.
#[inline]
fn host_is_at_or_under(host: &str, apex: &str) -> bool {
    if host.is_ascii() && apex.is_ascii() {
        let (h, a) = (host.as_bytes(), apex.as_bytes());
        return h.eq_ignore_ascii_case(a)
            || (h.len() > a.len()
                && h[h.len() - a.len()..].eq_ignore_ascii_case(a)
                && h[h.len() - a.len() - 1] == b'.');
    }
    let (h, a) = (host.to_lowercase(), apex.to_lowercase());
    let (hb, ab) = (h.as_bytes(), a.as_bytes());
    hb == ab
        || (hb.len() > ab.len()
            && &hb[hb.len() - ab.len()..] == ab
            && hb[hb.len() - ab.len() - 1] == b'.')
}

#[inline]
pub fn valid_url(url_str: &str) -> bool {
    if url_str.starts_with("about:") {
        return true;
    }

    let Some(scheme_end) = url_str.find("://") else {
        return false;
    };

    let scheme = &url_str[..scheme_end];
    if scheme.is_empty() || !scheme.chars().all(|c| c.is_ascii_alphanumeric()) {
        return false;
    }

    let rest = &url_str[scheme_end + 3..];
    if rest.is_empty() {
        return false;
    }

    let host_end = rest.find('/').unwrap_or(rest.len());
    !rest[..host_end].is_empty()
}

pub fn check_comment(comment: &str, user_changes: bool) -> bool {
    let Some(caps) = COMMIT_PATTERN.captures(comment) else {
        eprintln!("Invalid format. Use: A: <url>, M: <text>, or P: <url>");
        return false;
    };

    let indicator = &caps[1];
    let content = &caps[4];

    match indicator {
        "M" if content.trim().is_empty() => {
            eprintln!("M: commits require a description (e.g., M: Update filters)");
            false
        }
        "M" => true,
        "A" | "P" if !user_changes => {
            eprintln!("You have indicated that you have added or removed a rule, but no changes were initially noted by the repository.");
            false
        }
        "A" | "P" if !valid_url(content) => {
            eprintln!("A: and P: commits require a URL (e.g., A: https://github.com/...)");
            false
        }
        "A" | "P" => true,
        _ => false,
    }
}

// =============================================================================
// Repository Commands
// =============================================================================

pub fn build_base_command(repo: &RepoDefinition, location: &Path, git_binary: Option<&str>) -> Vec<String> {
    let mut cmd = vec![git_binary.unwrap_or(repo.name).to_string()];

    if repo.location_option.ends_with('=') {
        cmd.push(format!("{}{}", repo.location_option, location.display()));
    } else {
        cmd.push(repo.location_option.to_string());
        cmd.push(location.display().to_string());
    }

    if let Some(repo_opt) = repo.repo_directory_option {
        let repo_dir = location.join(repo.directory);
        if repo_opt.ends_with('=') {
            cmd.push(format!("{}{}", repo_opt, repo_dir.display()));
        } else {
            cmd.push(repo_opt.to_string());
            cmd.push(repo_dir.display().to_string());
        }
    }

    cmd
}

/// Check if git command is available
#[inline]
pub fn git_available() -> bool {
    git_binary_available("git")
}

/// Whether the git binary fop is actually configured to use will run.
///
/// `--git-binary` may point somewhere other than `PATH`, in which case asking
/// about plain `git` answers a different question than the one being asked.
pub fn git_binary_available(binary: &str) -> bool {
    Command::new(binary)
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn check_repo_changes(base_cmd: &[String], repo: &RepoDefinition) -> Option<bool> {
    if base_cmd.is_empty() {
        return None;
    }
    let output = Command::new(&base_cmd[0])
        .args(&base_cmd[1..])
        .args(repo.check_changes)
        .output()
        .ok()?;

    Some(!output.stdout.is_empty())
}

pub fn get_diff(base_cmd: &[String], repo: &RepoDefinition) -> Option<String> {
    let output = Command::new(&base_cmd[0])
        .args(&base_cmd[1..])
        .args(repo.difference)
        .output()
        .ok()?;

    String::from_utf8(output.stdout).ok()
}

// =============================================================================
// Diff Display
// =============================================================================

#[inline]
fn is_large_change(diff: &str) -> bool {
    const LARGE_LINES_THRESHOLD: usize = 25;

    let changed_lines = diff
        .lines()
        .filter(|line| {
            // `+++`/`---` are headers only in the header block, but a diff
            // shown here always carries exactly one pair per file, so counting
            // by prefix is off by at most that pair -- and a rule beginning
            // with `+` would otherwise not count toward the threshold at all.
            if line.starts_with("+++ ") || line.starts_with("--- ") {
                false
            } else {
                line.starts_with('+') || line.starts_with('-')
            }
        })
        .count();

    changed_lines > LARGE_LINES_THRESHOLD
}

/// Prompt user to restore changes
fn prompt_restore(base_cmd: &[String], no_color: bool) -> io::Result<bool> {
    let _ = no_color; // rustyline doesn't support colored prompts
    let input = read_input("Would you like to restore the previous state before this change? [y/N]: ", &[]);
    
    if input.eq_ignore_ascii_case("y") {
        let status = Command::new(&base_cmd[0])
            .args(&base_cmd[1..])
            .args(["restore", "."])
            .status()?;
        
        if status.success() {
            println!("Changes restored successfully.");
            return Ok(true);
        } else {
            eprintln!("Failed to restore changes.");
        }
    }
    
    Ok(false)
}

#[inline]
fn print_diff_line(line: &str, no_color: bool) {
    if no_color {
        println!("{}", line);
    } else if line.starts_with('+') && !line.starts_with("+++") {
        println!("{}", line.green());
    } else if line.starts_with('-') && !line.starts_with("---") {
        println!("{}", line.red());
    } else {
        println!("{}", line);
    }
}

fn print_diff(diff: &str, no_color: bool) {
    for line in diff.lines() {
        print_diff_line(line, no_color);
    }
}

// =============================================================================
// Pull Request Operations
// =============================================================================

/// Get list of available remotes
#[inline]
fn get_remotes(base_cmd: &[String]) -> Vec<String> {
    let output = Command::new(&base_cmd[0])
        .args(&base_cmd[1..])
        .arg("remote")
        .output()
        .ok();

    match output {
        Some(o) if o.status.success() => {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        }
        _ => vec![],
    }
}

/// Get remote to use - origin if exists, otherwise prompt or use single remote
pub fn get_remote_name(base_cmd: &[String], no_color: bool) -> Option<String> {
    let remotes = get_remotes(base_cmd);
    
    if remotes.is_empty() {
        eprintln!("No remotes found.");
        return None;
    }
    
    // Use origin if available
    if remotes.iter().any(|r| r == "origin") {
        println!("Using remote: origin");
        return Some("origin".to_string());
    }
    
    // Single remote - use it
    if remotes.len() == 1 {
        println!("Using remote: {}", remotes[0]);
        return Some(remotes[0].clone());
    }
    
    // Multiple remotes, no origin - prompt
    prompt_for_remote(&remotes, no_color)
}

/// Get the remote URL for constructing PR link
#[inline]
fn get_remote_url(base_cmd: &[String], remote: &str) -> Option<String> {
    let output = Command::new(&base_cmd[0])
        .args(&base_cmd[1..])
        .args(["remote", "get-url", remote])
        .output()
        .ok()?;

    let s = String::from_utf8_lossy(&output.stdout);
    Some(s.trim().to_string()).filter(|s| !s.is_empty())
}

/// Get current branch name
#[inline]
fn get_current_branch(base_cmd: &[String]) -> Option<String> {
    let output = Command::new(&base_cmd[0])
        .args(&base_cmd[1..])
        .args(["rev-parse", "--abbrev-ref", "HEAD"])
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    String::from_utf8(output.stdout).ok().and_then(|s| {
        let branch = s.trim();
        // In detached HEAD state, git prints "HEAD" (not a real branch name).
        if branch.is_empty() || branch == "HEAD" {
            None
        } else {
            Some(branch.to_string())
        }
    })
}

/// Get the short commit hash of HEAD
#[inline]
fn get_head_short_hash(base_cmd: &[String]) -> Option<String> {
    let output = Command::new(&base_cmd[0])
        .args(&base_cmd[1..])
        .args(["rev-parse", "--short=8", "HEAD"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Print the "your commit did NOT land on the default branch" recovery steps.
///
/// `base` comes from `refs/remotes/<remote>/HEAD`, so the ranges must be
/// remote-qualified: a single-branch CI clone may have no local branch of that
/// name at all (a bare `base..branch` then dies with "ambiguous argument"),
/// and a stale local one would make `cherry-pick` re-apply commits that are
/// already pushed. `git checkout <base>` stays bare — git DWIMs it into a
/// tracking branch, which is exactly what is wanted there.
fn print_no_upstream_advice(base_cmd: &[String], branch: &str, head: &str, indent: &str) {
    // Non-prompting: this runs inside an error path, so it must never block on
    // input. `origin` when it exists, else the only remote, else `origin`.
    let remotes = get_remotes(base_cmd);
    let remote = if remotes.iter().any(|r| r == "origin") || remotes.len() != 1 {
        "origin".to_string()
    } else {
        remotes[0].clone()
    };
    // `get_default_branch` returns None only after <remote>/HEAD, <remote>/main
    // and <remote>/master have all failed to resolve, so there is no branch to
    // name: a `<remote>/master..` range would be guaranteed `bad revision`.
    // Emit only the upstream route rather than commands that cannot run.
    // On the default branch itself the cherry-pick route is likewise useless —
    // it ends in `git branch -D <base>`, which git refuses for the checked-out
    // branch.
    let base = get_default_branch(base_cmd, &remote).filter(|base| base != branch);
    if let Some(base) = base {
        eprintln!("{}If you meant to commit to {} (typical case):", indent, base);
        eprintln!("    git log --oneline {}/{}..{}   # everything on the branch, not just {}", remote, base, branch, head);
        eprintln!("    git checkout {}", base);
        eprintln!("    git cherry-pick {}/{}..{}", remote, base, branch);
        eprintln!("    git push");
        eprintln!("    git branch -D {}   # only once the log above is all pushed", branch);
        eprintln!("{}If '{}' really is a feature branch you want to publish:", indent, branch);
    } else {
        eprintln!("{}To publish '{}' and set its upstream:", indent, branch);
    }
    eprintln!("    git push --set-upstream {} {}", remote, branch);
}

/// Strip a `[user[:password]@]` prefix from an authority.
///
/// Neither end of this is simple: a git-stored password may contain `@` *or*
/// `/` (base64 tokens routinely do), so the authority does not reliably end at
/// the first `/`; and a path may contain an `@` that is not userinfo at all
/// (`/u/r@v2`). So anchor on the last `@` whose following text actually looks
/// like a host — dotted or `localhost`, and carrying the rest of the path.
fn strip_userinfo(rest: &str) -> &str {
    for (at, _) in rest.rmatch_indices('@') {
        let candidate = &rest[at + 1..];
        let host = candidate.split(['/', ':']).next().unwrap_or(candidate);
        let looks_like_host = host.contains('.') || host == "localhost";
        // Real userinfo precedes the path, so the host carries it; the only
        // exception is an authority-only remote, which has no path at all.
        let carries_path = candidate.contains('/') || !rest.contains('/');
        if looks_like_host && carries_path {
            return candidate;
        }
    }
    rest
}

/// Convert a git remote URL to a browser-friendly HTTPS URL
#[inline]
pub(crate) fn remote_url_to_https(url: &str) -> String {
    let url = url.trim();
    // `[git+]ssh://[user@]host[:port]/path` — normalise to https, drop userinfo.
    if let Some(rest) = ["ssh://", "git+ssh://", "ssh+git://"]
        .iter()
        .find_map(|prefix| url.strip_prefix(prefix))
    {
        let (hostpart, path) = rest.split_once('/').unwrap_or((rest, ""));
        let host = hostpart.rsplit('@').next().unwrap_or(hostpart);
        let host = host.split(':').next().unwrap_or(host);
        return format!("https://{}/{}", host, path.trim_end_matches(".git"));
    }
    // Credentials in the remote (`https://x-access-token:TOKEN@host/...`, common
    // in CI) must never reach the printed "Commit successful" line. `http://`
    // counts too: a self-hosted host served over plain http is exactly where an
    // embedded token shows up. The scheme is preserved rather than upgraded,
    // since such a host may not answer on https at all.
    if let Some((scheme, rest)) = url
        .strip_prefix("https://")
        .map(|rest| ("https://", rest))
        .or_else(|| url.strip_prefix("http://").map(|rest| ("http://", rest)))
    {
        return format!("{}{}", scheme, strip_userinfo(rest).trim_end_matches(".git"));
    }
    // scp form, `[user@]host:path` — the user is not always `git` (deploy keys
    // use `deploy@`, `forgejo@`, …), and it is userinfo either way.
    if let Some((hostpart, path)) = url.split_once(':') {
        // Anything but a bare host before the ':' means this is not scp form:
        // a '/' makes it a path, a leading "//" in the remainder makes it some
        // other scheme (`git://`, `file://`), and a one-character hostpart is
        // a Windows drive letter (`C:\repo`). Those are left alone.
        if !hostpart.contains('/') && !path.starts_with("//") && hostpart.chars().count() > 1 {
            let host = hostpart.rsplit('@').next().unwrap_or(hostpart);
            return format!("https://{}/{}", host, path.trim_end_matches(".git"));
        }
    }
    url.trim_end_matches(".git").to_string()
}

/// Substitute `{base}` and `{sha}` placeholders in `template`. Pure helper
/// for unit testing. Unknown placeholders are preserved verbatim.
pub fn apply_commit_url_template(template: &str, base: &str, sha: &str) -> String {
    template.replace("{base}", base).replace("{sha}", sha)
}

/// Pick a sensible default commit URL template based on the host extracted
/// from a base URL like `https://host/user/repo`. Bitbucket uses `/commits/`
/// (plural); everything else uses `/commit/`.
pub fn default_template_for_base(base: &str) -> &'static str {
    // Strip userinfo and port, as is_excluded_host does — otherwise
    // `bitbucket.org:443` and `git@bitbucket.org` miss the check and get the
    // wrong (singular) template.
    let host = base
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or(base)
        .split('/')
        .next()
        .unwrap_or("")
        .rsplit('@')
        .next()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("");
    if host_is_at_or_under(host, "bitbucket.org") {
        "{base}/commits/{sha}"
    } else {
        "{base}/commit/{sha}"
    }
}

/// Get the commit URL for HEAD.
///
/// If `template` is `Some`, it's used verbatim with `{base}` and `{sha}`
/// placeholders. Otherwise the default is picked based on the host —
/// Bitbucket gets `/commits/<sha>` (plural); github/gitlab/gitea/forgejo/
/// codeberg/sourcehut and self-hosted variants get `/commit/<sha>`.
fn get_commit_url(base_cmd: &[String], template: Option<&str>) -> Option<String> {
    let hash = get_head_short_hash(base_cmd)?;
    let remote_url = get_remote_url(base_cmd, "origin")?;
    let base_url = remote_url_to_https(&remote_url);
    let tmpl = template.unwrap_or_else(|| default_template_for_base(&base_url));
    Some(apply_commit_url_template(tmpl, &base_url, &hash))
}

/// Prompt user to select a remote
fn prompt_for_remote(remotes: &[String], no_color: bool) -> Option<String> {
    println!("Available remotes: {}", 
        if no_color {
            remotes.join(", ")
        } else {
            remotes.iter().map(|s| s.yellow().to_string()).collect::<Vec<_>>().join(", ")
        }
    );
    
    loop {
        let input = read_input("Enter remote name: ", &[]);
        if input.is_empty() {
            return None;
        }
        if remotes.iter().any(|r| r == &input) {
            return Some(input);
        }
        
        eprintln!("Remote \"{}\" not found. Please try again.", input);
    }
}

/// Substitute the placeholders in a PR URL template.
///
/// `{body}` is percent-encoded, the branch names are not: a branch may hold
/// `/` and `#`, which a forge expects to see in the path of a compare URL.
pub fn apply_pr_url_template(
    template: &str,
    base: &str,
    base_branch: &str,
    pr_branch: &str,
    body: Option<&str>,
) -> String {
    let out = template
        .replace("{base}", base)
        .replace("{base_branch}", base_branch)
        .replace("{pr_branch}", pr_branch);
    match body {
        Some(b) => out.replace("{body}", &urlencoding::encode(b)),
        // A template that asks for a body but has none left behind gets the
        // placeholder removed rather than printed.
        None => out.replace("{body}", ""),
    }
}

/// The PR form a host is known to use, or `None` when it cannot be guessed.
///
/// Gitea and Forgejo take GitHub's compare shape, which is what brings
/// codeberg.org in; `--commit-mask-exempt-hosts` already names that family in
/// its own help text, so FOP knew those users existed while handing them
/// "create it manually" here.
///
/// Bitbucket is deliberately absent. Its form takes query parameters this has
/// not verified, and a confidently wrong link is worse than none -- it is
/// served by `--pr-url-template=` instead, with everything else detection
/// cannot name: private GitLab, a forge on a custom domain, cgit.
pub fn default_pr_url_template_for_base(base: &str) -> Option<&'static str> {
    let host = base
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .split('/')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if host.contains("gitlab") {
        Some("{base}/-/merge_requests/new?merge_request[source_branch]={pr_branch}&merge_request[target_branch]={base_branch}&merge_request[description]={body}")
    } else if host.contains("github") {
        Some("{base}/compare/{base_branch}...{pr_branch}?expand=1&body={body}")
    } else if host.contains("codeberg") || host.contains("gitea") || host.contains("forgejo") {
        Some("{base}/compare/{base_branch}...{pr_branch}")
    } else {
        None
    }
}

/// Drop a trailing `&name=` or `?name=` with nothing after it.
///
/// Named by shape rather than by name: this used to strip the two parameters
/// the built-in templates use, so `--pr-url-template` with no body left a
/// dangling `&text=` of its own. A placeholder in the middle of a template
/// cannot be cleaned up this way and is left as the author wrote it.
fn strip_trailing_empty_param(url: String) -> String {
    if !url.ends_with('=') {
        return url;
    }
    match url.rfind(['&', '?']) {
        // The last segment has to be exactly `name=`: anything else ending in
        // `=` is a value, not an empty parameter.
        Some(i) if !url[i + 1..url.len() - 1].contains('=') => url[..i].to_string(),
        _ => url,
    }
}

/// Convert git remote URL to web URL and generate PR/MR link
pub(crate) fn generate_pr_url(
    remote: &str,
    base_branch: &str,
    pr_branch: &str,
    body: Option<&str>,
    template: Option<&str>,
) -> Option<String> {
    // Share the one normaliser: this used to keep a weaker private copy that
    // passed an https remote through verbatim, so a CI remote's token was
    // printed in the "Create PR at:" line, and that only knew the `git@` scp
    // prefix — `ssh://` and deploy-key remotes fell through to None.
    let base_url = remote_url_to_https(remote);
    if !base_url.starts_with("https://") && !base_url.starts_with("http://") {
        return None;
    }
    
    // An empty body is no body: `pr-show-changes` can produce one when nothing
    // was rewritten, and the alternative is a link ending in a blank
    // parameter.
    let body = body.filter(|b| !b.is_empty());
    // An explicit template wins; otherwise the host decides, and an unknown
    // host still declines rather than guess.
    let tmpl = match template {
        Some(t) if !t.trim().is_empty() => t,
        _ => default_pr_url_template_for_base(&base_url)?,
    };
    let url = apply_pr_url_template(tmpl, &base_url, base_branch, pr_branch, body);
    // The body placeholder is dropped when there is nothing to put in it, so
    // the parameter it sat in goes too rather than being sent empty.
    let url = if body.is_none() { strip_trailing_empty_param(url) } else { url };
    Some(url)
}

/// Switch to a branch
fn checkout_branch(base_cmd: &[String], branch: &str) -> io::Result<bool> {
    Command::new(&base_cmd[0])
        .args(&base_cmd[1..])
        .args(["checkout", branch])
        .status()
        .map(|s| s.success())
}

/// Get added lines from git diff
/// Absolute path of the repository's working tree root.
///
/// Diff paths are relative to this, which is not necessarily the directory fop
/// was pointed at -- `-C sections/` still reports `sections/list.txt`.
pub fn repo_root(base_cmd: &[String]) -> Option<std::path::PathBuf> {
    let output = Command::new(&base_cmd[0])
        .args(&base_cmd[1..])
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let root = String::from_utf8(output.stdout).ok()?;
    let root = root.trim();
    (!root.is_empty()).then(|| std::path::PathBuf::from(root))
}

/// Added lines in the diff against `base`, or against the working tree when
/// `base` is `None`.
///
/// CI needs the former: by then the work is committed, so a working-tree diff
/// is empty and nothing would be checked at all.
pub fn get_added_lines_against(
    base_cmd: &[String],
    base: Option<&str>,
) -> Option<Vec<crate::fop_typos::Addition>> {
    let mut args = vec!["diff", "--no-color", "-U0"];
    if let Some(base) = base {
        args.push(base);
    }
    let output = Command::new(&base_cmd[0])
        .args(&base_cmd[1..])
        .args(&args)
        .output()
        .ok()?;
    // A failed diff -- a base that does not exist, a shallow clone without the
    // parent commit -- must not come back as an empty list, or an audit built
    // on it passes having checked nothing.
    if !output.status.success() {
        return None;
    }
    Some(parse_added_lines(&String::from_utf8(output.stdout).ok()?))
}

/// What HEAD holds for a file in the working tree.
pub enum AtHead {
    /// The committed content -- the file's own, or, for a renamed file, that
    /// of the path it was renamed from.
    Content(String),
    /// Confirmed not in HEAD: a new file, or an unborn branch.
    Absent,
    /// Could not be established. Callers must not assume there is nothing.
    Unknown,
}

/// The committed content behind a working-tree file.
///
/// `path` is relative to the repository root, as the diff reports it. Absence
/// is confirmed rather than inferred from a failed `git show`: that also fails
/// for a file renamed since HEAD -- whose committed rules live under its old
/// name, which `git diff` follows -- and when git itself fails. Read as "no
/// committed rules", either let `--remove-bad-rules` delete a merged line
/// holding a committed rule.
pub fn file_at_head(base_cmd: &[String], path: &str) -> AtHead {
    let git = |args: &[&str]| {
        Command::new(&base_cmd[0]).args(&base_cmd[1..]).args(args).output().ok()
    };
    let show = |p: &str| {
        git(&["show", &format!("HEAD:{}", p)])
            .filter(|o| o.status.success())
            .and_then(|o| String::from_utf8(o.stdout).ok())
    };
    if let Some(content) = show(path) {
        return AtHead::Content(content);
    }
    // No commit at all: nothing is committed anywhere. `--verify --quiet`
    // exits 1 for a ref that does not exist and 128 when git itself fails, and
    // only the first means there is nothing to lose.
    match git(&["rev-parse", "--verify", "--quiet", "HEAD"]).map(|o| o.status.code()) {
        Some(Some(0)) => {}
        Some(Some(1)) => return AtHead::Absent,
        _ => return AtHead::Unknown,
    }
    // Renamed since HEAD: the diff's own rename detection, against HEAD, which
    // is what the additions were read from.
    let Some(renames) = git(&["diff", "--name-status", "-M", "HEAD"]).filter(|o| o.status.success())
    else {
        return AtHead::Unknown;
    };
    let renames = String::from_utf8_lossy(&renames.stdout);
    for entry in renames.lines() {
        let fields: Vec<&str> = entry.split('\t').collect();
        if let [status, from, to] = fields[..] {
            if status.starts_with('R') && to == path {
                return show(from).map_or(AtHead::Unknown, AtHead::Content);
            }
        }
    }
    // Positively absent: listed nowhere in HEAD's tree.
    match git(&["ls-tree", "--name-only", "HEAD", "--", &format!(":(top){}", path)]) {
        Some(o) if o.status.success() && o.stdout.iter().all(|b| b.is_ascii_whitespace()) => AtHead::Absent,
        _ => AtHead::Unknown,
    }
}

/// The empty tree's id, as this repository spells it.
///
/// Asked of git rather than hard-coded: `4b825dc6...` is the SHA-1 id, and in a
/// repository using SHA-256 object ids it does not exist, so the diff failed
/// and the add-time checks silently did not run. Hashing empty input on stdin
/// rather than `/dev/null` keeps it working on Windows.
fn empty_tree(base_cmd: &[String]) -> Option<String> {
    let output = Command::new(&base_cmd[0])
        .args(&base_cmd[1..])
        .args(["hash-object", "-t", "tree", "--stdin"])
        .stdin(std::process::Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let id = String::from_utf8(output.stdout).ok()?.trim().to_string();
    (!id.is_empty()).then_some(id)
}

/// Added lines the next commit will carry, as the add-time checks see them.
///
/// Against HEAD, not the index. The commit is `commit -a`, which takes staged
/// and unstaged changes alike, but a bare `git diff` shows only the unstaged
/// half -- so a rule already `git add`ed was invisible to every check here and
/// was then committed unexamined. On an unborn branch there is no HEAD; the
/// empty tree stands in, making every tracked line an addition.
pub fn get_added_lines(base_cmd: &[String]) -> Option<Vec<crate::fop_typos::Addition>> {
    let has_head = Command::new(&base_cmd[0])
        .args(&base_cmd[1..])
        .args(["rev-parse", "--verify", "--quiet", "HEAD"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if has_head {
        get_added_lines_against(base_cmd, Some("HEAD"))
    } else {
        get_added_lines_against(base_cmd, Some(&empty_tree(base_cmd)?))
    }
}

/// Parse `git diff -U0` output into the lines it adds.
pub(crate) fn parse_added_lines(diff: &str) -> Vec<crate::fop_typos::Addition> {
    use crate::fop_typos::Addition;

    let mut added = Vec::new();
    let mut current_file = String::new();
    let mut line_num: usize = 0;
    // A `+++ ` line is only a header before the first hunk of a file. Inside a
    // hunk it is content: a rule whose own text is `++ b/evil.txt` arrives as
    // `+++ b/evil.txt`, and reading that as a header dropped the rule, left
    // the line counter behind, and silently repointed every later addition at
    // a file the commit never touched.
    let mut in_hunk = false;

    for line in diff.lines() {
        if line.starts_with("diff --git ") || line.starts_with("diff --cc ") {
            in_hunk = false;
            // Combined diffs -- a merge in progress -- use two status columns
            // and `@@@` hunk headers, which nothing here parses. Better to
            // report nothing than to report wrong lines.
            if line.starts_with("diff --cc ") {
                return Vec::new();
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("+++ ").filter(|_| !in_hunk) {
            // core.quotepath renders unusual names as `"b/na\303\257ve.txt"`.
            // Unquoting octal escapes is not worth it here, but the name must
            // still change, or every addition in the hunk is attributed to the
            // previous file.
            let rest = rest.trim();
            current_file = rest
                .strip_prefix("b/")
                .or_else(|| rest.strip_prefix("\"b/").and_then(|r| r.strip_suffix('"')))
                .unwrap_or(rest)
                .to_string();
        } else if line.starts_with("@@ ") {
            in_hunk = true;
            // Parse line number from @@ -x,y +n,m @@
            if let Some(plus_pos) = line.find(" +") {
                let rest = &line[plus_pos + 2..];
                 if let Some(end) = rest.find([',', ' ']) {
                    line_num = rest[..end].parse().unwrap_or(0);
                }
            }
        } else if let Some(content) = line.strip_prefix('+') {
            // One `+` is the diff's marker; the rest belongs to the rule. A
            // rule that itself starts with `+` therefore appears as `+++...`
            // and must not be mistaken for the `+++ b/file` header above,
            // which the branch that handles it requires a space after. Testing
            // for `+++` here instead skipped such a rule *and* left the line
            // counter behind, so every later finding named the wrong line and
            // failed the content check that guards removal.
            let content = content.to_string();
            if !content.is_empty() {
                added.push(Addition {
                    file: current_file.clone(),
                    line_num,
                    content,
                });
            }
            line_num += 1;
        } else if line.starts_with(' ') {
            // Context line (not present with -U0, but correct if that ever changes)
            line_num += 1;
        } else if line.starts_with('\\') {
            // "\ No newline at end of file" marker; does not advance line numbers
        }
    }
    added
}

/// Get the default branch name (main, master, etc.) - internal use
#[inline]
pub(crate) fn get_default_branch(base_cmd: &[String], remote: &str) -> Option<String> {
    // Try to get from remote HEAD
    let output = Command::new(&base_cmd[0])
        .args(&base_cmd[1..])
        .args(["symbolic-ref", &format!("refs/remotes/{}/HEAD", remote), "--short"])
        .output()
        .ok()?;

    if output.status.success() {
        let branch = String::from_utf8_lossy(&output.stdout);
        let branch = branch.trim();
        let prefix = format!("{}/", remote);
        return branch.strip_prefix(&prefix).map(|s| s.to_string());
    }

    // Fallback: check if main or master exists
    for branch in &["main", "master"] {
        let status = Command::new(&base_cmd[0])
            .args(&base_cmd[1..])
            .args(["show-ref", "--verify", &format!("refs/remotes/{}/{}", remote, branch)])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .ok()?;

        if status.success() {
            return Some(branch.to_string());
        }
    }

    None
}

/// Create a pull request branch and return PR URL
#[allow(clippy::too_many_arguments)]
pub fn create_pull_request(
    repo: &RepoDefinition,
    base_cmd: &[String],
    message: &str,
    remote: &str,
    pr_branch_override: &Option<String>,
    quiet: bool,
    show_changes: bool,
    no_color: bool,
    commit_paths: Option<&[PathBuf]>,
    pr_url_template: Option<&str>,
) -> io::Result<Option<String>> {
    // Nothing FOP manages has changed, so there is no PR to raise. Checked
    // before the branch is created, and before `git commit -- ` with an empty
    // pathspec would commit the index instead of nothing.
    if commit_paths.is_some_and(|paths| paths.is_empty()) {
        println!("\nNo filter list has changed, so there is nothing to open a PR for.");
        return Ok(None);
    }
    // Show diff first
    let diff = match get_diff(base_cmd, repo) {
        Some(d) if !d.is_empty() => d,
        _ => {
            println!("\nNo changes have been recorded by the repository.");
            return Ok(None);
        }
    };

    if !quiet {
        println!("\nThe following changes will be included in the PR:");
        print_diff(&diff, no_color);
    }

    // Get current branch (to return to later)
    let current_branch = get_current_branch(base_cmd).unwrap_or_else(|| "master".to_string());

    // Get base branch for PR (user override > auto-detect > current)
    let base_branch = pr_branch_override
        .clone()
        .or_else(|| get_default_branch(base_cmd, remote))
        .unwrap_or_else(|| current_branch.clone());

    // Create branch name with timestamp
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let pr_branch = format!("fop-update-{}", timestamp);

    if !quiet {
        println!("\nCreating PR branch '{}'...", pr_branch);
    }

    // Create and checkout new branch
    let mut cmd = Command::new(&base_cmd[0]);
    cmd.args(&base_cmd[1..])
        .args(["checkout", "-b", &pr_branch]);
    if quiet {
        cmd.arg("--quiet");
    }
    let status = cmd.status()?;
    if !status.success() {
        eprintln!("Failed to create branch {}", pr_branch);
        return Ok(None);
    }

    // Commit changes, under the same scope a direct commit uses: a PR that
    // carries an unrelated file is no better than a push that does.
    let status = run_commit(base_cmd, repo, message, commit_paths)?;
    if !status.success() {
        eprintln!("Failed to commit changes");
        let _ = checkout_branch(base_cmd, &current_branch);
        return Ok(None);
    }

    // Push branch
    if !quiet {
        println!("Pushing branch to {}...", remote);
    }
    let mut cmd = Command::new(&base_cmd[0]);
    cmd.args(&base_cmd[1..])
        .args(["push", "-u", remote, &pr_branch]);
    if quiet {
        cmd.arg("--quiet");
    }
    let status = cmd.status()?;
    if !status.success() {
        eprintln!("Failed to push branch {}", pr_branch);
        // Switch back to original branch
        let _ = checkout_branch(base_cmd, &current_branch);
        return Ok(None);
    }

    // Switch back to original branch
    let _ = checkout_branch(base_cmd, &current_branch);

    // Build PR body if show_changes enabled
    let pr_body = if show_changes {
        let body = format_pr_changes();
        if body.is_empty() { None } else { Some(body) }
    } else {
        None
    };

    // Generate PR URL
    let pr_url = get_remote_url(base_cmd, remote)
        .and_then(|remote| {
            generate_pr_url(&remote, &base_branch, &pr_branch, pr_body.as_deref(), pr_url_template)
        });

    if let Some(ref url) = pr_url {
        println!("\n{}", "Pull request branch pushed successfully!".green());
        println!("\nCreate PR at:\n  {}", url.cyan());
    } else {
        println!(
            "\nBranch '{}' pushed. Create PR/MR manually in your git web interface.",
            pr_branch
        );
    }

    Ok(pr_url)
}


/// Run the commit, limited to `paths` when the caller supplied a scope.
///
/// `git commit -m <msg> -- <paths>` records the working-tree content of exactly
/// those paths and leaves everything else modified, where `commit -a` stages the
/// whole tree. That sweep is how 16.6 MB of `fop-linux`/`fop-mac`/`fop-win.exe`
/// reached the easylist repository inside automated "M: Update" commits: the
/// binary was copied in while a publish script was running, and the script's
/// commit took it along with the list it meant to update.
///
/// `None` keeps the old sweeping form, which is what `--commit-all` asks for.
pub(crate) fn run_commit(
    base_cmd: &[String],
    repo: &RepoDefinition,
    message: &str,
    paths: Option<&[PathBuf]>,
) -> io::Result<std::process::ExitStatus> {
    let mut cmd = Command::new(&base_cmd[0]);
    cmd.args(&base_cmd[1..]);
    match paths {
        Some(paths) => {
            cmd.args(repo.commit_scoped).arg(message).arg("--").args(paths);
        }
        None => {
            cmd.args(repo.commit).arg(message);
        }
    }
    cmd.status()
}

/// A commit git refused, as an error rather than a discarded exit status.
///
/// `commit -a` practically never failed -- it had the whole tree to commit, so
/// dropping its status was harmless. With a pathspec it exits non-zero whenever
/// none of the scoped paths has anything to commit, and the discarded status
/// then printed "Commit successful" with the previous commit's URL over a commit
/// that never happened. Returned as an `Err` so the caller says so; each caller
/// also marks the run unpublished, which is what makes it exit 1. The scripts
/// read FOP's output, and a clean exit on a commit that did not happen is the
/// one thing they cannot tell from a publish.
fn commit_failed(status: std::process::ExitStatus) -> io::Error {
    let how = match status.code() {
        Some(code) => format!("exited {}", code),
        None => "was killed by a signal".to_string(),
    };
    io::Error::other(format!(
        "git commit {}: nothing was committed and nothing published, and the changes are \
         still in the working tree",
        how
    ))
}

// =============================================================================
// Commit Operations
// =============================================================================

/// A path git reported as changed against HEAD, repo-relative.
///
/// `--porcelain -z` rather than the default form: without `-z` git quotes any
/// path holding a space, quote or non-ASCII byte and escapes it C-style, so the
/// text would have to be unquoted again to be handed back as an argument. `-z`
/// emits the raw bytes with a NUL terminator and no quoting at all.
///
/// Rename and copy records carry two NUL-separated fields, the new path then
/// the old one. Both are returned: committing only the new path records an
/// addition and leaves the deletion behind, which is a worse tree than either
/// end of the rename alone.
pub fn changed_paths(base_cmd: &[String]) -> Option<Vec<PathBuf>> {
    let output = Command::new(&base_cmd[0])
        .args(&base_cmd[1..])
        .args(["status", "--porcelain", "-z", "--untracked-files=no"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let mut paths = Vec::new();
    let mut fields = output.stdout.split(|b| *b == 0);
    while let Some(record) = fields.next() {
        // "XY PATH": two status columns, a space, then the path. Anything
        // shorter is the trailing empty field after the final NUL.
        if record.len() < 4 {
            continue;
        }
        let (x, y) = (record[0], record[1]);
        paths.push(bytes_to_path(&record[3..]));
        if matches!(x, b'R' | b'C') || matches!(y, b'R' | b'C') {
            match fields.next() {
                Some(old) if !old.is_empty() => paths.push(bytes_to_path(old)),
                _ => break,
            }
        }
    }
    Some(paths)
}

/// Whether git reports anything to commit under `path`.
///
/// Asked of git with the path as a pathspec rather than matched against
/// [`changed_paths`], so the comparison is git's own. Matching by hand would
/// mean rendering the path the way git prints it -- forward slashes, repo
/// relative -- and a `\` from a Windows `PathBuf` would read as unchanged and
/// turn a real commit into a silent no-op.
///
/// `None` when git could not be asked, which the caller must not read as "no
/// changes".
pub fn path_has_changes(base_cmd: &[String], path: &Path) -> Option<bool> {
    let output = Command::new(&base_cmd[0])
        .args(&base_cmd[1..])
        .args(["status", "--porcelain", "-z", "--untracked-files=no", "--"])
        .arg(path)
        .output()
        .ok()?;
    output.status.success().then_some(!output.stdout.is_empty())
}

/// git hands back path bytes, which on unix are not necessarily UTF-8. Going
/// through `String` would replace the invalid ones and name a file that does
/// not exist, so the bytes become an `OsStr` directly where the platform allows
/// it.
#[cfg(unix)]
fn bytes_to_path(bytes: &[u8]) -> PathBuf {
    use std::os::unix::ffi::OsStrExt;
    PathBuf::from(std::ffi::OsStr::from_bytes(bytes))
}

#[cfg(not(unix))]
fn bytes_to_path(bytes: &[u8]) -> PathBuf {
    PathBuf::from(String::from_utf8_lossy(bytes).into_owned())
}

/// What became of a pull and push.
pub(crate) enum PushOutcome {
    Pushed,
    /// The push failed; git's stderr, left unprinted for the caller: when a
    /// retry will follow, git's raw rejection is not what should be shown.
    Rejected(String),
    /// The pull stopped in a conflict, which has been reported; nothing was
    /// pushed.
    Stopped,
}

/// Set once a commit was made but could not be published, so FOP exits
/// non-zero at the end and a script driving it can tell -- the conflict before
/// committing already did, but every failure after it exited 0.
static UNPUBLISHED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn mark_unpublished() {
    UNPUBLISHED.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// Exit 1 if a commit could not be published. Called once the run is over,
/// so everything after the push (warnings flushed to file, diffs written)
/// still happens.
pub fn exit_if_unpublished() {
    if UNPUBLISHED.load(std::sync::atomic::Ordering::Relaxed) {
        std::process::exit(1);
    }
}

/// How to finish a rebase that stopped in a conflict. The commit is intact:
/// it is only waiting on the conflict.
fn print_rebase_conflict_help() {
    eprintln!("  Merge conflict detected. To resolve:");
    eprintln!("    1. git status                  # see conflicted files");
    eprintln!("    2. <edit files to resolve>");
    eprintln!("    3. git add <files>");
    eprintln!("    4. git rebase --continue");
    eprintln!("    5. git push");
    eprintln!("  Or abandon the rebase:  git rebase --abort");
}

/// A git command whose messages FOP reads to decide what happened: `(fetch
/// first)`, `CONFLICT`, `no upstream branch` and the rest are translated under
/// a non-English locale, where none of them would match and a lost push race
/// would read as some other failure. The C locale keeps them in English.
fn git_command(base_cmd: &[String]) -> Command {
    let mut cmd = Command::new(&base_cmd[0]);
    cmd.args(&base_cmd[1..]).env("LC_ALL", "C");
    cmd
}

/// Fetch, then rebase the branch onto its upstream.
///
/// `git pull --rebase` is one command for this and was what ran here, but it
/// works in two steps with FETCH_HEAD between them: the fetch writes every ref
/// it brought and marks the ones to merge, then the rebase reads them back.
/// That file is shared and unlocked, so a second git fetch in the same
/// repository landing in the gap leaves two refs marked for merge and the pull
/// dies with "Cannot rebase onto multiple branches" -- which is what easylist
/// saw, the lists being sorted by loops that run several scripts over one
/// clone. Raced against a single concurrent fetch, the pull failed 59 times in
/// 60; this form, 0 in 60, because a remote-tracking ref is read in place of
/// that file. The commit was never at risk either way, the pull being advisory
/// and the push going ahead regardless, but a scary fatal in the log and a
/// skipped rebase are worth not having.
///
/// The two commands report as one: their streams are joined so a caller prints
/// what `git pull` printed, and a fetch that fails returns on its own, there
/// being nothing newly fetched to rebase onto.
fn fetch_and_rebase(
    base_cmd: &[String],
    repo: &RepoDefinition,
    autostash: bool,
) -> std::io::Result<std::process::Output> {
    let fetched = git_command(base_cmd).args(repo.fetch).output()?;
    if !fetched.status.success() {
        return Ok(fetched);
    }
    let mut cmd = git_command(base_cmd);
    cmd.args(repo.rebase);
    if autostash {
        cmd.arg("--autostash");
    }
    let rebased = cmd.arg(repo.upstream).output()?;
    Ok(std::process::Output {
        status: rebased.status,
        stdout: [fetched.stdout, rebased.stdout].concat(),
        stderr: [fetched.stderr, rebased.stderr].concat(),
    })
}

/// Did a sync actually bring the branch up to date?
///
/// The distinction the pre-push skip rests on. `fetch_and_rebase` returns `Ok`
/// whenever the commands *ran*, carrying their exit status inside -- so a fetch
/// that failed, or a rebase that found no upstream, is still an `Ok`. Reading
/// only that would mark the branch synced when nothing synced, and the push
/// would then skip its own fetch as well, going out stale.
///
/// The callers discard this result otherwise, which is what makes the
/// difference easy to get wrong and worth naming.
pub(crate) fn sync_succeeded(result: &std::io::Result<std::process::Output>) -> bool {
    result.as_ref().is_ok_and(|out| out.status.success())
}

/// Execute pull and push.
#[inline]
pub(crate) fn pull_and_push(
    base_cmd: &[String],
    repo: &RepoDefinition,
    git_quiet: bool,
    // Separate from `git_quiet` (`quiet || limited_quiet`) on purpose:
    // --limited-quiet only suppresses the directory listing, so it must not
    // swallow the actionable pull-failure advice.
    quiet: bool,
    // The caller already fetched and rebased, successfully, with nothing since
    // but its own commit. See the sync below for why that is worth knowing.
    already_synced: bool,
) -> PushOutcome {
    let mut outcome = PushOutcome::Pushed;
    let echo = |out: &std::process::Output| {
        if !git_quiet && !out.stdout.is_empty() {
            print!("{}", String::from_utf8_lossy(&out.stdout));
        }
        if !git_quiet && !out.stderr.is_empty() {
            eprint!("{}", String::from_utf8_lossy(&out.stderr));
        }
    };

    // Sync before pushing -- unless the caller just did, successfully, and has
    // done nothing since but commit.
    //
    // A fetch costs about 2.7s against the easylist remote, where a whole sort
    // is 0.04s, and the lists publish around 270 times a day: repeating it here
    // spends roughly 12 minutes a day inside the publish lock, which is time a
    // concurrent run spends queued behind it. What it buys is avoiding a push
    // rejected by something that landed in the window between the caller's
    // rebase and this push -- rare, and already handled, since a rejected push
    // goes to `rebase_and_retry_push`, which rebases and retries up to
    // PUSH_RETRIES times.
    if !already_synced {
    match fetch_and_rebase(base_cmd, repo, false) {
        Ok(out) if out.status.success() => echo(&out),
        Ok(out) => {
            let stderr_text = String::from_utf8_lossy(&out.stderr);
            if !stderr_text.is_empty() {
                eprint!("{}", stderr_text);
            }
            // A rebase that stopped in a conflict is still in progress, with
            // HEAD detached. Pushing from there only fails, in a cascade of
            // errors that never mention the conflict.
            if has_unmerged_paths(base_cmd) {
                eprintln!(
                    "\nThe pull after committing hit a conflict with changes pushed since, \
                     so nothing was pushed. Your commit is safe, but not yet published."
                );
                print_rebase_conflict_help();
                return PushOutcome::Stopped;
            }
            // Surface a suggested fix without blocking the push, since in many
            // cases (leftover rebase state, no upstream changes) the push still
            // goes through fine.
            diagnose_pull_failure(&stderr_text, quiet);
        }
        Err(e) => eprintln!("Git command failed: {}", e),
    }
    }

    match git_command(base_cmd).args(repo.push).output() {
        Ok(out) if out.status.success() => echo(&out),
        Ok(out) => {
            outcome = PushOutcome::Rejected(String::from_utf8_lossy(&out.stderr).into_owned());
        }
        Err(e) => {
            eprintln!("Git command failed: {}", e);
            outcome = PushOutcome::Rejected(String::new());
        }
    }
    outcome
}

/// Whether a failed push was rejected only because the remote branch moved on
/// since our pull -- another push landed first -- which a rebase and a retry
/// fix. `cannot lock ref` and `incorrect old value provided` are the same race
/// lost at the last moment, while the server updates the branch.
pub(crate) fn remote_moved_on(push_error: &str) -> bool {
    push_error.contains("fetch first")
        || push_error.contains("non-fast-forward")
        || push_error.contains("cannot lock ref")
        || push_error.contains("incorrect old value provided")
        || push_error.contains("Updates were rejected")
}

/// Handle a failed push: rebase and retry when enabled, else say what to run.
#[allow(clippy::too_many_arguments)]
fn handle_push_failure(
    push_error: &str,
    rebase_on_fail: bool,
    base_cmd: &[String],
    repo: &RepoDefinition,
    quiet: bool,
    comment: Option<&str>,
    no_color: bool,
    is_masked: bool,
    commit_url_template: Option<&str>,
) {
    let published = rebase_on_fail
        && rebase_and_retry_push(base_cmd, repo, quiet, push_error, comment, no_color, is_masked, commit_url_template, RETRY_BUDGET);
    if !rebase_on_fail {
        eprint!("{}", push_error);
        eprintln!("Push failed. Run 'git pull --rebase' then 'git push'.");
    }
    if !published {
        mark_unpublished();
    }
}

/// An interrupted rebase or `git am` left behind in the repository.
#[derive(Debug, PartialEq, Eq)]
pub enum RebaseState {
    /// `.git/rebase-merge` -- an interactive or merge-backend rebase.
    Merge,
    /// `.git/rebase-apply` -- `git rebase --apply`, or `git am`.
    Apply,
}

impl RebaseState {
    fn dir_name(&self) -> &'static str {
        match self {
            RebaseState::Merge => "rebase-merge",
            RebaseState::Apply => "rebase-apply",
        }
    }
}

/// Is a rebase part-finished in this repository?
///
/// Read from the filesystem rather than from `git status`, because that is where
/// git itself keeps the answer and because the interesting case is a *stale*
/// directory, which `git status` reports inconsistently once no rebase is
/// actually running.
///
/// The git directory is resolved through the same helper the repository lock
/// uses, so a worktree is answered for itself: its rebase state lives in
/// `.git/worktrees/<name>/`, and reading the main clone's would both miss its
/// own interrupted rebase and refuse to run over somebody else's.
pub fn rebase_in_progress(location: &Path) -> Option<RebaseState> {
    let dir = crate::fop_lock::git_dir(location)?;
    [RebaseState::Merge, RebaseState::Apply]
        .into_iter()
        .find(|state| dir.join(state.dir_name()).is_dir())
}

/// Refuse to run, naming the state and how to clear it.
///
/// Checked before anything is read or written, not after a push has already
/// failed. Three of twelve concurrent pairs left a stale `rebase-merge` behind,
/// and every later run in that clone then failed somewhere in the middle of its
/// own git flow -- the pull reporting it, long after the lists had been
/// rewritten. Worse, an interrupted rebase can leave conflict markers in the
/// working tree, and sorting that tree writes them into the lists in sorted
/// order whether or not a commit follows. Stopping first is the only point at
/// which nothing has been touched.
pub fn report_rebase_in_progress(state: &RebaseState, location: &Path) -> ! {
    let dir = state.dir_name();
    eprintln!(
        "\nA rebase is unfinished in {}: .git/{} exists, so FOP has not sorted or committed anything.",
        location.display(),
        dir
    );
    eprintln!("  Finish or abandon it first:");
    eprintln!("    git status                  # see whether a rebase is really in progress");
    match state {
        RebaseState::Merge => {
            eprintln!("    git rebase --continue       # after resolving, or:");
            eprintln!("    git rebase --abort          # to abandon it");
        }
        RebaseState::Apply => {
            eprintln!("    git am --continue           # after resolving, or:");
            eprintln!("    git am --abort              # or: git rebase --abort");
        }
    }
    eprintln!("  If it says no rebase is in progress, the directory is stale:");
    eprintln!("    rm -fr .git/{}", dir);
    std::process::exit(1);
}

/// Print an actionable suggested fix for a failed `git pull`.
fn diagnose_pull_failure(stderr_text: &str, quiet: bool) {
    // Advice, not an error — the push usually still goes through. Under
    // --quiet this fired on every transient pull failure in CI.
    if quiet {
        return;
    }
    if stderr_text.contains("rebase-merge directory") {
        eprintln!("\nPull failed: leftover rebase-merge state from a previous interrupted rebase. Suggested fix:");
        eprintln!("    git status                  # check if a rebase is actually in progress");
        eprintln!("    git rebase --abort          # if so, abort it");
        eprintln!("    # If the directory is stale and 'abort' says no rebase in progress:");
        eprintln!("    rm -fr .git/rebase-merge");
    } else if stderr_text.contains("no upstream") || stderr_text.contains("does not point to a branch") {
        // `git pull` printed the fix itself; `git rebase` states the fact and
        // stops, so the fix is said here.
        eprintln!("\nPull failed: this branch has no upstream to rebase onto. Suggested fix:");
        eprintln!("    git branch --set-upstream-to=origin/<branch>   # or: git checkout <branch>");
    } else if stderr_text.contains("rebase-apply") {
        eprintln!("\nPull failed: leftover rebase-apply / am state. Suggested fix:");
        eprintln!("    git am --abort              # or: git rebase --abort");
        eprintln!("    # If the directory is stale: rm -fr .git/rebase-apply");
    } else {
        eprintln!(
            "\nWarning: pre-push pull failed. Push will still be attempted — if it succeeds, your commit landed despite the pull error."
        );
    }
}

/// Get the short name of the currently checked-out branch.
fn current_branch_name(base_cmd: &[String]) -> Option<String> {
    let output = Command::new(&base_cmd[0])
        .args(&base_cmd[1..])
        .args(["branch", "--show-current"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let name = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if name.is_empty() { None } else { Some(name) }
}

/// Whether the working tree holds an unresolved merge.
///
/// `git pull --rebase --autostash` exits 0 even when popping the stash
/// conflicts -- it reports "Applying autostash resulted in conflicts. Your
/// changes are safe in the stash" and leaves markers in the files. The exit
/// status cannot be used to detect that; unmerged index entries can.
fn has_unmerged_paths(base_cmd: &[String]) -> bool {
    Command::new(&base_cmd[0])
        .args(&base_cmd[1..])
        .args(["ls-files", "--unmerged"])
        .output()
        .is_ok_and(|o| o.status.success() && !o.stdout.is_empty())
}

/// Explain an unresolved merge and how to get back to a clean tree, then stop.
///
/// Exits non-zero rather than returning: the author's changes were not
/// committed, and a script that cannot tell that from success will report a
/// clean run and move on -- which is how a conflict went unnoticed long enough
/// to lose rules from a list.
fn report_unresolved_merge(base_cmd: &[String]) -> ! {
    eprintln!(
        "\nThe pull before committing left an unresolved merge, so nothing was \
         committed -- committing now would have put conflict markers in the list \
         and pushed them."
    );
    eprintln!("  Resolve it:");
    eprintln!("    git status                     # see the conflicted files");
    eprintln!("    <edit files to resolve>");
    eprintln!("    git add <files>");
    eprintln!("  Or discard the pulled-in changes and keep yours:");
    eprintln!("    git checkout --theirs . && git add -A");
    if Command::new(&base_cmd[0])
        .args(&base_cmd[1..])
        .args(["stash", "list"])
        .output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("autostash"))
    {
        eprintln!("  Your own changes are also in the stash:  git stash list");
    }
    std::process::exit(1);
}

/// Push attempts after the first fails, each after a fresh rebase. More than
/// one, since on a busy repository the retry can lose the same race again.
/// Rebase-and-retry cycles after a rejected push, and fetch attempts when the
/// remote cannot be reached. Both are settable in `.fopconfig`, since what is
/// worth waiting for depends on the remote: easylist pushes to GitHub over
/// ssh, where a race is common and an outage brief, but a self-hosted remote
/// on a flaky link may want the fetch tried more often, and a quiet clone with
/// one publisher needs neither.
static PUSH_RETRIES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(5);
static FETCH_RETRIES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(3);

/// Apply `push-retries` and `fetch-retries` from the config, each bounded.
///
/// Bounded because both are spent with the repository lock held: a run that
/// keeps retrying keeps every other FOP queued behind it, and a waiting FOP
/// gives up after ten minutes. One is the floor -- a single attempt, no retry
/// -- since zero would mean not pushing or not fetching at all, which is what
/// `--no-commit` and `--no-rebase-on-fail` are for.
pub fn set_retry_limits(push: Option<usize>, fetch: Option<usize>) {
    use std::sync::atomic::Ordering::Relaxed;
    if let Some(n) = push {
        PUSH_RETRIES.store(n.clamp(1, 20), Relaxed);
    }
    if let Some(n) = fetch {
        FETCH_RETRIES.store(n.clamp(1, 10), Relaxed);
    }
}

/// Ceiling on the whole retry sequence, push cycles and fetch waits together.
///
/// The two limits nest -- the fetch retry sits inside each push cycle -- so
/// they multiply rather than add, and bounding each one alone was not enough:
/// `push-retries = 20` with `fetch-retries = 10` is a legal pair that would
/// spend half an hour sleeping, while every other FOP waiting for the
/// repository lock gives up after `fop_lock::WAIT_LIMIT`. Half that limit, so
/// the rest of the run -- the sort, the commit, the push itself -- still fits
/// inside what a waiter will sit through.
pub(crate) const RETRY_BUDGET: std::time::Duration =
    std::time::Duration::from_secs(crate::fop_lock::WAIT_LIMIT.as_secs() / 2);

/// Whether one more retry, and the wait before it, still fit `budget`.
pub(crate) fn within_retry_budget(
    spent: std::time::Duration,
    next_wait: std::time::Duration,
    budget: std::time::Duration,
) -> bool {
    spent.saturating_add(next_wait) < budget
}

/// Drive the real retry loop with a chosen budget, so the two places that
/// spend it are exercised rather than only the arithmetic they call. This one
/// stays while the other test accessors went: it fixes seven arguments the
/// tests have no opinion about, rather than passing a call straight through.
#[cfg(test)]
pub(crate) fn rebase_and_retry_push_for_test(
    base_cmd: &[String],
    budget: std::time::Duration,
) -> bool {
    rebase_and_retry_push(
        base_cmd,
        &GIT,
        true,
        "! [rejected] main -> main (fetch first)\n",
        None,
        true,
        false,
        None,
        budget,
    )
}

pub(crate) fn push_retries() -> usize {
    PUSH_RETRIES.load(std::sync::atomic::Ordering::Relaxed)
}

pub(crate) fn fetch_retries() -> usize {
    FETCH_RETRIES.load(std::sync::atomic::Ordering::Relaxed)
}

/// How many times the fetch is tried when it fails for a reason that reads as
/// the network, and how long between: 2s, then 4s, so a blip of a few seconds
/// costs one run its wait rather than its publish. Short on purpose -- the
/// repository lock is held throughout, and the loops come back in minutes
/// anyway, so a longer outage is better left to the next run.
const FETCH_RETRY_WAIT: std::time::Duration = std::time::Duration::from_secs(2);

/// Does a git failure read as the network rather than the repository?
///
/// Only these are worth asking again. A conflict, a missing upstream or a key
/// git will not accept are answers, not outages, and retrying them wastes the
/// wait and holds the lock for nothing.
pub(crate) fn transient_network_failure(stderr: &str) -> bool {
    // An unusable key says "Could not read from remote repository" too, so the
    // refusals are checked first.
    const SETTLED: [&str; 3] = ["Permission denied", "publickey", "Repository not found"];
    if SETTLED.iter().any(|s| stderr.contains(s)) {
        return false;
    }
    // Not "Could not read from remote repository": git prints that for any
    // transport failure, a misspelt path included, and every real outage also
    // prints the cause below it -- so keying on the cause costs nothing and
    // stops a bad remote spending the wait.
    const TRANSIENT: [&str; 15] = [
        // ssh, which is how easylist is pushed
        "Could not resolve hostname",
        "Temporary failure in name resolution",
        "kex_exchange_identification",
        // https, worded by curl rather than ssh: a clone over https says
        // "Could not resolve host:" where ssh says "hostname", so a remote on
        // Gitea, GitLab or anything self-hosted got no retry at all until this
        // was measured against both transports.
        "Could not resolve host",
        "Could not resolve proxy",
        "RPC failed",
        "returned error: 5",
        // either transport
        "Connection timed out",
        "Connection refused",
        "Connection reset",
        "Operation timed out",
        "Operation too slow",
        "The remote end hung up unexpectedly",
        "Failed to connect",
        "early EOF",
    ];
    TRANSIENT.iter().any(|s| stderr.contains(s))
}

/// Attempt rebase and retry push after initial push failure. Whether the
/// commit was published.
#[allow(clippy::too_many_arguments)]
fn rebase_and_retry_push(base_cmd: &[String], repo: &RepoDefinition, quiet: bool, first_error: &str, comment: Option<&str>, no_color: bool, is_masked: bool, commit_url_template: Option<&str>, budget: std::time::Duration) -> bool {
    // The usual cause is benign -- someone else pushed first -- and git's raw
    // "! [remote rejected] ... failed to push" reads as if the commit were
    // lost, so say what is happening instead. Anything else, git says best.
    if remote_moved_on(first_error) {
        if !quiet {
            eprintln!("Push rejected: the remote branch moved on (another push landed first). Rebasing and retrying...");
        }
    } else {
        eprint!("{}", first_error);
        if !quiet {
            eprintln!("Push failed. Attempting rebase...");
        }
    }
    // Spent across every cycle and wait below, not per attempt: see
    // `RETRY_BUDGET` for why the per-knob bounds do not cover the pair.
    let retry_started = std::time::Instant::now();
    for attempt in 1..=push_retries() {
        let Ok(mut output) = fetch_and_rebase(base_cmd, repo, true) else {
            eprintln!("Rebase failed to execute. Run manually:");
            eprintln!("    git pull --rebase --autostash && git push");
            return false;
        };

        // A fetch that never reached the remote is worth asking again, and it
        // is safe to: `fetch_and_rebase` returns the fetch's own failure
        // before the rebase begins, so the working tree is untouched and there
        // is nothing to undo between tries.
        let mut tries = 1;
        while !output.status.success()
            && tries < fetch_retries()
            && transient_network_failure(&String::from_utf8_lossy(&output.stderr))
        {
            let wait = FETCH_RETRY_WAIT * tries as u32;
            let spent = retry_started.elapsed();
            if !within_retry_budget(spent, wait, budget) {
                if !quiet {
                    eprintln!(
                        "Could not reach the remote, and {}s of the {}s retry budget is spent. Stopping here: the repository lock is held meanwhile.",
                        spent.as_secs(),
                        budget.as_secs()
                    );
                }
                break;
            }
            if !quiet {
                eprintln!(
                    "Could not reach the remote. Trying again in {}s ({} of {})...",
                    wait.as_secs(),
                    tries + 1,
                    fetch_retries()
                );
            }
            std::thread::sleep(wait);
            tries += 1;
            let Ok(again) = fetch_and_rebase(base_cmd, repo, true) else {
                eprintln!("Rebase failed to execute. Run manually:");
                eprintln!("    git pull --rebase --autostash && git push");
                return false;
            };
            output = again;
        }

        if !output.status.success() {
            let stderr_text = String::from_utf8_lossy(&output.stderr);
            if !stderr_text.is_empty() {
                eprint!("{}", stderr_text);
            }
            let has_conflict = stderr_text.contains("CONFLICT")
                || stderr_text.contains("could not apply")
                || stderr_text.contains("Merge conflict");
            let no_upstream = stderr_text.contains("no upstream")
                || stderr_text.contains("no tracking information");
            eprintln!("\nRebase failed. Suggested fix:");
            if no_upstream {
                let branch = current_branch_name(base_cmd).unwrap_or_else(|| "<branch>".to_string());
                let head = get_head_short_hash(base_cmd).unwrap_or_else(|| "<sha>".to_string());
                eprintln!("  Current branch '{}' has no upstream — your commit was NOT published.", branch);
                print_no_upstream_advice(base_cmd, &branch, &head, "  ");
            } else if has_conflict {
                print_rebase_conflict_help();
            } else {
                eprintln!("    git rebase --abort           # restore pre-rebase state");
                eprintln!("    git pull --rebase --autostash");
                eprintln!("    git push");
            }
            return false;
        }

        // Same trap as the pre-commit pull: the rebase above exits 0 with the
        // stash pop conflicted. Pushing now would publish whatever the rebase
        // produced and report success. The commit exists by now, so the
        // pre-commit message ("nothing was committed") would be wrong here.
        if has_unmerged_paths(base_cmd) {
            eprintln!(
                "\nThe rebase before retrying left unresolved files in the working tree, \
                 so nothing was pushed. Your commit is safe, but not yet published."
            );
            eprintln!("  Resolve them (git status, edit, git add), then:  git push");
            return false;
        }

        let Ok(retry) = git_command(base_cmd)
            .args(repo.push)
            .output() else {
            eprintln!("Push failed to execute. Retry manually: git push");
            return false;
        };

        if retry.status.success() {
            if !quiet {
                use owo_colors::OwoColorize;
                println!("Push succeeded after rebase.");
                let commit_url = get_commit_url(base_cmd, commit_url_template).unwrap_or_default();
                let label = if is_masked { "Commit message (masked):" } else { "Commit message:" };
                if no_color {
                    if let Some(c) = comment {
                        println!("{}   {}", label, c);
                    }
                    if !commit_url.is_empty() {
                        println!("Commit successful:  {}", commit_url);
                    }
                } else {
                    if let Some(c) = comment {
                        println!("{}  {}",
                            label.purple().bold(),
                            c.white().bold()
                        );
                    }
                    if !commit_url.is_empty() {
                        println!("{}  {}",
                            "Commit successful:".purple().bold(),
                            commit_url.white().bold()
                        );
                    }
                }
            }
            return true;
        }

        let stderr_text = String::from_utf8_lossy(&retry.stderr);
        if remote_moved_on(&stderr_text) && attempt < push_retries() {
            let spent = retry_started.elapsed();
            if within_retry_budget(spent, std::time::Duration::ZERO, budget) {
                if !quiet {
                    eprintln!("The remote moved on again. Retrying ({}/{})...", attempt + 1, push_retries());
                }
                continue;
            }
            // Falls through to the advice below, which leaves the commit in
            // place and says what to run: better than holding the lock past
            // what another FOP will wait for it.
            if !quiet {
                eprintln!(
                    "The remote moved on again, but {}s of the {}s retry budget is spent. Stopping here: the repository lock is held meanwhile.",
                    spent.as_secs(),
                    budget.as_secs()
                );
            }
        }
        if !stderr_text.is_empty() {
            eprint!("{}", stderr_text);
        }
        let no_upstream = stderr_text.contains("no upstream branch")
            || stderr_text.contains("has no upstream branch");
        if no_upstream {
            let branch = current_branch_name(base_cmd).unwrap_or_else(|| "<branch>".to_string());
            let head = get_head_short_hash(base_cmd).unwrap_or_else(|| "<sha>".to_string());
            eprintln!("\nPush failed: branch '{}' has no upstream — your commit was NOT published.", branch);
            print_no_upstream_advice(base_cmd, &branch, &head, "");
        } else {
            eprintln!("\nPush still failed after rebasing ({} of {} retries used). Suggested fix:", attempt, push_retries());
            eprintln!("    git pull --rebase --autostash");
            eprintln!("    git push");
        }
        return false;
    }
    // Every pass returns; the loop cannot run out
    false
}

#[allow(clippy::too_many_arguments)]
pub fn commit_changes(
    repo: &RepoDefinition,
    base_cmd: &[String],
    original_difference: bool,
    no_msg_check: bool,
    no_color: bool,
    no_large_warning: bool,
    quiet: bool,
    limited_quiet: bool,
    rebase_on_fail: bool,
    git_message: &Option<String>,
    history: &[String],
    commit_mask: Option<u8>,
    commit_mask_users: &[String],
    commit_mask_bare: bool,
    commit_mask_exempt_hosts: &[String],
    commit_url_template: Option<&str>,
    commit_paths: Option<&[PathBuf]>,
) -> io::Result<()> {
    let git_quiet = quiet || limited_quiet;
    // Apply commit_mask only if either (a) no user allowlist is configured, or
    // (b) the current git user.name is in the allowlist (case-insensitive).
    let effective_mask: Option<u8> = match commit_mask {
        Some(level) if !commit_mask_users.is_empty() => {
            let username = Command::new(&base_cmd[0])
                .args(&base_cmd[1..])
                .args(["config", "user.name"])
                .output()
                .ok()
                .and_then(|o| String::from_utf8(o.stdout).ok())
                .map(|s| s.trim().to_lowercase())
                .unwrap_or_default();
            if !username.is_empty() && commit_mask_users.iter().any(|u| u == &username) {
                Some(level)
            } else {
                None
            }
        }
        other => other,
    };
    let diff = match get_diff(base_cmd, repo) {
        Some(d) if !d.is_empty() => d,
        _ => {
            println!("\nNo changes have been recorded by the repository.");
            return Ok(());
        }
    };

    // Something changed, but nothing FOP is responsible for. Committing here
    // would mean `git commit -- ` with an empty pathspec, which commits the
    // index rather than nothing; stopping is both correct and what the caller
    // has already explained to the user.
    if commit_paths.is_some_and(|paths| paths.is_empty()) {
        println!("\nNo filter list has changed, so there is nothing to commit.");
        return Ok(());
    }

    if !quiet {
        println!("\nThe following changes have been recorded by the repository:");
        print_diff(&diff, no_color);
    }

    // If git message provided via CLI, use it directly
    if let Some(message) = git_message {
        if message.trim().is_empty() {
            eprintln!("Error: Empty commit message provided");
            return Ok(());
        }
        if !no_msg_check && !check_comment(message, original_difference) {
            eprintln!("Error: Invalid commit message format. Use M:/A:/P: prefix.");
            return Ok(());
        }

        if !quiet {
            println!("Committing with message: {}", message);
        }

        // Pull latest before committing to avoid orphaned commits from post-commit
        // rebase. Whether it worked is carried to the push below, which repeats
        // this fetch only when it did not.
        let synced = sync_succeeded(&fetch_and_rebase(base_cmd, repo, true));

        // A conflicted list is still a list, so it is inside the commit scope:
        // if the pull left a conflict, the commit below would take the markers
        // and push them with "Commit successful" printed over the top of it.
        // Under --commit-all it would take every other conflicted file too.
        if has_unmerged_paths(base_cmd) {
            report_unresolved_merge(base_cmd);
        }

        let masked = effective_mask
            .map(|lvl| mask_urls_in_message_ext(message, lvl, commit_mask_bare, commit_mask_exempt_hosts))
            .unwrap_or(std::borrow::Cow::Borrowed(message.as_str()));
        let is_masked = masked.as_ref() != message.as_str();

        let status = run_commit(base_cmd, repo, masked.as_ref(), commit_paths)?;
        if !status.success() {
            mark_unpublished();
            return Err(commit_failed(status));
        }

        let outcome = pull_and_push(base_cmd, repo, git_quiet, quiet, synced);
        if let PushOutcome::Rejected(push_error) = &outcome {
            handle_push_failure(push_error, rebase_on_fail, base_cmd, repo, quiet, Some(masked.as_ref()), no_color, is_masked, commit_url_template);
        } else if matches!(outcome, PushOutcome::Stopped) {
            mark_unpublished();
        } else if !quiet {
            let commit_url = get_commit_url(base_cmd, commit_url_template).unwrap_or_default();
            if no_color {
                println!("Commit successful:  {}", commit_url);
            } else {
                print!(
                    "{}",
                    "Commit successful:".purple().bold()
                );
                if !commit_url.is_empty() {
                    print!("  {}", commit_url.white().bold());
                }
                println!();
            }
        }
        return Ok(());
    }

    // Check for large changes
    if !no_large_warning && !original_difference && is_large_change(&diff) {
        if no_color {
            println!("\nThis is a large change. Are you sure you want to proceed?");
        } else {
            println!(
                "\n{}",
                "This is a large change. Are you sure you want to proceed?".yellow()
            );
        }
        let input = read_input("Please type 'YES' to continue: ", &[]);
        if input != "YES" {
            println!("Commit aborted.");
            let _ = prompt_restore(base_cmd, no_color);
            return Ok(());
        }
    }

    // Get commit comment
    loop {
        if no_color {
            println!("Please enter a valid commit comment (or ABORT to restore):");
        } else {
            println!(
                "{}",
                "Please enter a valid commit comment (or ABORT to restore):"
                    .white()
                    .bold()
            );
        }
        let comment = read_input("", history);
        if comment.is_empty() {
            println!("\nCommit aborted.");
            return Ok(());
        }

 
        // Check for ABORT command
        if comment.eq_ignore_ascii_case("ABORT") {
            println!("Restoring previous state...");
            let status = Command::new(&base_cmd[0])
                .args(&base_cmd[1..])
                .args(["restore", "."])
                .status()?;
            
            if status.success() {
                println!("Changes restored successfully.");
            } else {
                eprintln!("Failed to restore changes.");
            }
            return Ok(());
        }

        if no_msg_check || check_comment(&comment, original_difference) {
            if no_color {
                println!("Comment \"{}\" accepted.", comment);
            } else {
                println!(
                    "{} \"{}\" {}",
                    "Comment".green(),
                    comment.cyan(),
                    "accepted.".green()
                );
            }

            // Pull latest before committing to avoid orphaned commits from
            // post-commit rebase. Whether it worked is carried to the push
            // below, which repeats this fetch only when it did not.
            let synced = sync_succeeded(&fetch_and_rebase(base_cmd, repo, true));

            if has_unmerged_paths(base_cmd) {
                report_unresolved_merge(base_cmd);
            }

            // Apply URL masking after validation, before commit/display
            let masked_comment = effective_mask
                .map(|lvl| mask_urls_in_message_ext(&comment, lvl, commit_mask_bare, commit_mask_exempt_hosts).into_owned())
                .unwrap_or_else(|| comment.clone());
            let is_masked = masked_comment != comment;
            let msg_label = if is_masked { "Commit message (masked):" } else { "Commit message:" };

            // Execute commit
            let status = run_commit(base_cmd, repo, &masked_comment, commit_paths);

            match status {
                Err(e) => {
                    eprintln!("Unexpected error with commit: {}", e);
                    return Err(e);
                }
                Ok(status) if !status.success() => {
                    mark_unpublished();
                    return Err(commit_failed(status));
                }
                Ok(_) => {}
            }

            // Pull and push
            if !quiet {
                if no_color {
                    print!("Connecting to server. Please enter your password if required.");
                } else {
                    print!(
                        "{}",
                        "Connecting to server. Please enter your password if required.".magenta()
                    );
                }
                io::stdout().flush().ok();
            }

            let outcome = pull_and_push(base_cmd, repo, git_quiet, quiet, synced);
            if let PushOutcome::Rejected(push_error) = &outcome {
                if !quiet {
                    println!(); // finish the "Connecting" line
                }
                handle_push_failure(push_error, rebase_on_fail, base_cmd, repo, quiet, Some(&masked_comment), no_color, is_masked, commit_url_template);
            } else if matches!(outcome, PushOutcome::Stopped) {
                mark_unpublished();
            } else if !quiet {
                // Overwrite "Connecting to server..." with commit message + URL
                let commit_url = get_commit_url(base_cmd, commit_url_template).unwrap_or_default();
                if no_color {
                    println!("\r\x1b[2K\n{}   {}", msg_label, masked_comment);
                    print!("Commit successful:  {}", commit_url);
                } else {
                    print!("\r\x1b[2K\n");
                    println!("{}  {}",
                        msg_label.purple().bold(),
                        masked_comment.white().bold()
                    );
                    print!(
                        "{}",
                        "Commit successful:".purple().bold()
                    );
                    if !commit_url.is_empty() {
                        print!("  {}", commit_url.white().bold());
                    }
                }
                println!();
            }
            return Ok(());
        }
        println!();
    }
}
