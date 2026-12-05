# FOP - Filter Orderer and Preener (Rust Edition)

A Rust port of the EasyList FOP tool for sorting and cleaning ad-blocking filter lists.

## Features

- **Filter sorting**: Alphabetically sorts blocking rules and element hiding rules
- **Domain combining**: Merges rules with identical selectors/patterns but different domains
- **Covered subdomains**: Drops a domain another entry in the same list already covers, since a rule on `domain.com` applies to every host under it: `sub.domain.com##.ad` beside `domain.com##.ad` leaves `domain.com##.ad`. An exclusion keeps its entry, so `domain.com,~sub.domain.com` is untouched. `--no-drop-covered-domains` turns it off
- **Option normalization**: Converts uBO-specific options to standard ABP format (can be disabled)
- **Wildcard cleanup**: Removes unnecessary wildcards from filters
- **Validation**: Removes invalid/overly-broad rules (TLD-only, too short, etc.)
- **Git integration**: Commit changes directly to repositories (can be disabled)
- **easylist_adservers.txt validation**: Ensures rules start with `|` or `/`
- **:has-text() merging**: Combines rules with the same domains and base selector into a single regex. HTML filters (`##^...`) are never combined, because an exception cancels a rule by matching its selector text and a combined rule carries none of the original texts. `--no-combine-has-text` turns the rest off
- **Parallel processing**: Processes files in parallel via Rayon, using up to 8 worker threads. Past that, extra workers mostly buy memory rather than speed; set `--threads=N` (or `RAYON_NUM_THREADS`) to override

## Extended Syntax Support

FOP preserves extended filter syntax from various adblockers:

### uBlock Origin
- Scriptlet injection: `##+js(...)`, `##^script:has-text(...)`
- Procedural cosmetics: `:has-text()`, `:has()`, `:upward()`, `:remove()`, `:style()`, `:matches-css()`, `:xpath()`, `:remove-attr()`, `:remove-class()`, `:watch-attr()`, `:min-text-length()`, `:others()`
- Network options: `redirect=`, `redirect-rule=`, `removeparam=`, `denyallow=`, `replace=`, `header=`, `permissions=`, `to=`, `from=`, `method=`
- Regex domain rules: `/regex/##+js(...)`

### AdGuard
- Scriptlet injection: `#%#//scriptlet(...)`
- CSS injection: `#$#body { ... }`
- Exceptions: `#@%#`, `#@$#`

### Adblock Plus
- Extended selectors: `:-abp-has()`, `:-abp-contains()`, `:-abp-properties()`
- Action syntax: `{remove: true;}`, `{height:...}`, `{display:...}`
- Snippets: `#$#hide-if-contains`, `#$#simulate-mouse-event`

## Speed Comparison (FOP.py vs FOP Rust)
<img width="2052" height="1028" alt="foprs" src="https://github.com/user-attachments/assets/7c746d17-23dc-4ba7-8d6f-f3d168c93d4a" />

## Installation

```bash
npm install -g fop-cli
```

### Building from source (optional)

Requires Rust 1.80+ (https://rustup.rs)

```bash
cd fop-rs
cargo build --release
cp target/release/fop /usr/local/bin/  # or add to PATH
```

## Usage

```bash
# Sort filters in current directory (with commit prompt)
fop

# Sort filters in a specific directory
fop /path/to/easylist

# Sort without commit prompt (like FOP-nocommit.py)
fop --no-commit /path/to/easylist
fop -n .

# Sort without converting uBO options to ABP format
fop --no-ubo-convert /path/to/ublock-filters

# Sort multiple directories
fop -n ~/easylist ~/easyprivacy ~/fanboy-addon
```

## Command Line Options

| Option | Description |
|--------|-------------|
| `-n, --no-commit` | Just sort files, skip Git commit prompts |
| `--just-sort` | Alias for `--no-commit` |
| `--no-ubo-convert` | Skip uBO to ABP option conversion (keep `xhr`, `3p`, `1p`, etc.) |
| `--no-drop-covered-domains` | Keep a domain another entry in the same list already covers, instead of dropping it |
| `--no-combine-has-text` | Keep sibling `:has-text()` rules as separate rules, instead of combining them into one regex |
| `--sort-by-domain` | Incompatible with `--no-sort`, which wins. Order a mostly-cosmetic section by domain, then by selector within a domain, instead of by selector alone. Network rules in such a section are ordered with it, case-insensitively, as a mostly-network section already is |
| `--no-msg-check` | Skip commit message format validation (M:/A:/P:) |
| `--disable-ignored` | Disable hardcoded ignored files and folders for testing |
| `--no-sort` | Don't sort rules, just combine |
| `--alt-sort` | More correct sorting method |
| `--localhost` | Treat every file as a hosts file: entries sorted by host, and any line that is not an entry is dropped. A hosts file is recognised on its own, so this is only needed to force it |
| `--localhost-files=` | Force hosts-file handling on named files (comma-separated) |
| `--parse-adguard` | Globally Parse AdGuard extended CSS (#$?#, #@$?#, $$, $@$) |
| `--parse-adguard=FILE` | Files to parse as AdGuard extended CSS (comma-separated) |
| `--no-color` | Disable colored output |
| `--no-large-warning` | Disable large change warning prompt |
| `--backup` | Create .backup files before modifying |
| `--keep-empty-lines` | Keep empty lines in output |
| `--ignore-dot-domains` | Don't mention rules whose domain has no dot (`\|\|cfd^`, `\|\|countly-`). Such rules are kept either way |
| `--remove-non-domain-on-add` | Delete an added line that is a bare word rather than a domain (`isCookiesAccepted`). Opt-in: a bare word is a legal substring rule, so only additions are judged and a leading or trailing `-` or `_` exempts it |
| `--ignorefiles=` | Additional files to ignore (comma-separated, partial names) |
| `--ignoredirs=` | Additional directories to ignore (comma-separated, partial names) |
| `--ignore-all-but=` |  Only process these files, ignore all others (comma-separated) |
| `--file-extensions=` | File extensions to process (default: .txt) |
| `--comments=` | Comment line prefixes (default: !) |
| `--warning-output=` | Output warnings to file instead of stderr |
| `--git-message=` | Git commit message (skip interactive prompt) |
| `--history=` | Predefined commit messages for arrow key selection (comma-separated) |
| `--create-pr[=TITLE]` | Create PR branch instead of committing to current branch |
| `--git-pr-branch=NAME` | Base branch for PR (default: auto-detect main/master) |
| `--pr-show-changes` | Include rule changes (combines, merges, typos) in PR body |
| `--fix-typos` | Fix rule typos in all files during sort: cosmetic selectors and network patterns, such as `^^` for `^` or `\|\|\|\|host` for `\|\|host` |
| `--fix-typos-on-add` | Check rule typos in git additions before commit |
| `--check-rules-on-add` | Check git additions for rules that cannot work (empty selector, unbalanced brackets, malformed domain list, unknown or empty option, bare hostname, missing `||` anchor), and prompt before committing; with `--ci` it audits the committed diff and exits 1 on a defect |
| `--remove-bad-rules` | Delete defective lines instead of prompting, then commit what is left. Advice (a bare hostname, an unanchored host) is reported but kept, since it is legal syntax (implies `--check-rules-on-add`) |
| `--ignore-line-minimum` | Keep rules shorter than 3 characters instead of dropping them as malformed |
| `--min-rule-length=N` | Characters a rule must have to be kept: 3 by default, 0 for no floor. Raising it removes rules |
| `--auto-fix` | Auto-fix typos without prompting (use with --fix-typos-on-add) |
| `--only-sort-changed` | Only process files changed according to git |
| `--check-banned-list=FILE` | Check for banned domains in git additions |
| `--auto-banned-remove` | Auto-remove banned domains and commit |
| `--ci` | CI mode - exit with error code on failures (banned domains) |
| `--rebase-on-fail` | Auto `git pull --rebase --autostash` and retry when a push fails, up to 5 times when another push keeps landing first. Stops at a merge conflict with instructions to finish it. A commit that could not be published makes FOP exit 1. **On by default** |
| `--threads=N` | Worker threads for the parallel pool. Defaults to the core count capped at 8; overrides `RAYON_NUM_THREADS`. |
| `--no-rebase-on-fail` | Don't auto-rebase; print the suggested `git pull --rebase` command and stop (exit 1) |
| `--no-repo-lock` | Don't serialise against another FOP in the same repository. FOP otherwise holds `fop.lock` inside the git directory across the span that reads, rewrites, commits and pushes, waits up to 10 minutes for another run and stops if that run does not finish. Required when the calling script already holds that same lock file, since `flock` is not reentrant and FOP would otherwise wait on its own parent |
| `--commit-all` | Commit every changed file (`git commit -a`), not only the filter lists FOP manages. The behaviour before 6.2.3, kept as a rollback: a publish otherwise commits the lists and names anything else it left modified on stderr |
| `--commit-mask=N` | Mask URLs in commit messages (1=`[.]`, 2=`(.)`, 3=space, 4=preserve subdomain dot, 5=Unicode lookalike `․`) |
| `--no-commit-mask` | Disable URL masking even when `.fopconfig` sets `commit-mask` (`--commit-mask=0` cannot: 0 falls through to level 1) |
| `--commit-mask-users=u1,u2` | Restrict `--commit-mask` to these `git config user.name` values (lowercased) |
| `--commit-mask-bare` | Also mask bare hostnames without `http(s)://`. Risks false positives on filenames |
| `--no-commit-mask-bare` | Disable bare-hostname masking even when `.fopconfig` sets `commit-mask-bare` |
| `--commit-mask-exempt-hosts=h1,h2` | Additional apex hosts exempt from masking (e.g. self-hosted Gitea/Forgejo/GitLab) |
| `--commit-url-template=TMPL` | Override the `Commit successful:` URL template. Placeholders: `{base}`, `{sha}`. Auto-detects Bitbucket (`/commits/`); everything else defaults to `/commit/` |
| `--pr-url-template=` | PR link template for an unrecognised forge ({base}, {base_branch}, {pr_branch}, {body}) |
| `--ignore-config` | Ignore .fopconfig file, use only CLI args |
| `--output` | Output changed files with --changed suffix (no overwrite) |
| `--check-file[=FILE]` | Process a single file. With no file given, the whole location is checked, as a bare run does; `--check-file=` with an empty value is an error | 
| `--output-diff=FILE` | Output changes as diff (no files modified) | 
| `--quiet` | Limit console output, less verbose |
| `--limited-quiet` | Suppress directory listing only |
| `--add-timestamp=FILES` | Update timestamp for specific files only (comma-separated) |
| `--validate-checksum=FILES` | Validate checksum for specific files; exit 1 if any is wrong, missing, or unreadable |
| `--validate-checksum-and-fix=FILES` | Validate and fix invalid checksums, and add one where a file has none |
| `--add-checksum=FILES` | Add/update checksum for specific files (comma-separated). A file is left untouched when its checksum is already right, and comes out holding exactly one checksum line |
| `--add-sha256-checksum=` | Add a `! SHA256:` header to named files (comma-separated), beside the MD5 ABP checksum |
| `--add-timestamp` | Update timestamp in file header (Last Modified/Last Updated) |
| `--config-file=` | Custom config file path |
| `--show-config` | Show applied configuration and exit |
| `--git-binary=<path>` | Path to git binary (default: git in PATH) |
| `--benchmark[=N]` | Time the sort: one untimed warm-up, then N runs (default 5), reporting the median, min and max. Files are left untouched: no diff is built, and timestamps and checksums are not written |
| `--abp-convert` | Convert ABP extended selectors to uBO format |
| `--adguard-convert` | Promote a `:has-text()` rule's separator to AdGuard's spelling (`##` → `#?#`, `#@#` → `#@?#`) |
| `--convert-trusted` | Convert trusted scriptlets to non-trusted when value is safe |
| `-h, --help` | Show help message |
| `-V, --version` | Show version number |

FOP warns `Checksum not updated` when it rewrites a list that carries a `! Checksum:` line it is not updating, since sorting leaves such a checksum wrong. Set `add-checksum = true` for the file, or pass `--add-checksum=FILE`; `--quiet` and `--limited-quiet` silence the notice.

## Configuration File

Create `.fopconfig` in your working directory or home directory:

```ini
# Skip commit prompt
no-commit = false

# Skip uBO to ABP option conversion
no-ubo-convert = false

# Convert :-abp-has/:-abp-contains to :has/:has-text
abp-convert = false

# Promote :has-text() separators to AdGuard's #?# / #@?#
adguard-convert = false

# Keep a domain another entry in the same list already covers
no-drop-covered-domains = false
no-combine-has-text = false
sort-by-domain = false

# Skip commit message format validation
no-msg-check = false

# Skip sorting (only tidy and combine rules)
no-sort = false

# Alternative sorting method
alt-sort = false

# Treat every file as a hosts file (not needed for recognition, only to force it)
localhost = false

# Force hosts-file handling on named files only (comma-separated)
localhost-files =

# Disable colored output
no-color = false

# Disable large change warning prompt
no-large-warning = false

# Create .backup files before modifying
backup = false

# Keep empty lines in output
keep-empty-lines = false

# Don't mention rules whose domain has no dot
ignore-dot-domains = false

# Characters a rule must have to be kept; 3 by default, 0 for no floor.
# Raising it REMOVES rules -- over easylist's 201,258 a floor of 5 drops
# `t.me`, 7 drops sixteen and 8 drops 217, among them real ad-id patterns
# like `/72890-`. Each removal is reported. Bounded at 64
min-rule-length = 3

# Keep rules under the floor instead of dropping them (the same as 0 above)
ignore-line-minimum = false

# Comment line prefixes
comments = !

# Output warnings to file
warning-output =

# Write changes as a diff and modify nothing
output-diff =

# Path to the git binary (default: git in PATH)
git-binary =

# Additional files to ignore
ignorefiles = .json,.backup,.bak,.swp,.gz

# Additional directories to ignore
ignoredirs =

# File extensions to process
file-extensions = txt

# Process every file, ignoring the ignorefiles and ignoredirs lists above
disable-ignored = false

# Only process these files and ignore all others (comma-separated).
# Takes precedence over ignorefiles
ignore-all-but =

# Files to parse as AdGuard extended CSS (comma-separated). The per-file form
# is `parse-adguard = true` under a [filename] section
parse-adguard-files =

# Parse AdGuard extended CSS (#$?#, #@$?#, $$, $@$) in every file
parse-adguard = false

# Check the checksum and `! SHA256:` header of named files (comma-separated)
# and exit 1 if either does not match. The per-file form is
# `validate-checksum = true` under a [filename] section
validate-checksum =

# As above, but rewrite whichever header is wrong instead of failing. The SHA
# is repaired first, since the ABP checksum covers that line. Neither mode
# adds a header a list does not have. Per-file: `validate-checksum-and-fix =
# true` under a [filename] section
validate-checksum-and-fix =

# Add a `! SHA256:` header to named files (comma-separated), beside the ABP
# checksum rather than instead of it -- the ABP line stays MD5, which is what
# Adblock Plus validates. Written before the checksum, since the ABP digest
# covers this line. Usable with or without add-checksum. The per-file form is
# `add-sha256-checksum = true` under a [filename] section
add-sha256-checksum =

# A key below that names no files covers no files. On the command line the
# same options read an empty value as every file -- `--add-checksum=` covers
# the whole tree -- so a key left empty here is a placeholder, not a wildcard.

# Add or update the checksum, and the 'Last modified' header, in named files
# (comma-separated). These take FILE NAMES here, not true/false: a bare
# `add-checksum = true` names a file called "true" and does nothing. Use a
# [filename] section for the boolean form
add-checksum =
add-timestamp =

# Create PR branch instead of committing
create-pr =

# Include rule changes in PR body
pr-show-changes = false

# Base branch for PR (default: auto-detect)
git-pr-branch =

# Template for the "Create PR at:" link, for a forge FOP cannot name from the
# remote. Placeholders: {base}, {base_branch}, {pr_branch}, {body}.
# GitHub, GitLab, Codeberg, Gitea and Forgejo are detected without this
pr-url-template =

# Convert trusted scriptlets to non-trusted when value is safe
convert-trusted = false

# Rebase-and-retry cycles after a push the remote rejected, 1-20 (default 5).
# Both retry keys need `rebase-on-fail` left on: with it off, a rejected push
# is reported and nothing is retried
push-retries = 5
# Fetch attempts when the remote cannot be reached, 1-10 (default 3), 2s apart
# and widening. The fetch retry sits inside each push cycle, so the two
# multiply rather than add, and the whole sequence stops after half the time a
# FOP waiting for the repository lock will sit through -- the lock is held
# throughout, so no pair of these can outlast what is queued behind it
fetch-retries = 3
# Fix cosmetic typos during sort
fix-typos = false

# Check typos in git additions
fix-typos-on-add = false

# Check git additions for rules that cannot work
check-rules-on-add = false

# Delete defective lines instead of reporting them (the advice is kept either way)
remove-bad-rules = false

# Delete an added line that is a bare word, not a domain
remove-non-domain-on-add = false

# Auto-fix without prompting
auto-fix = false

# Only sort git-changed files (skip unchanged)
only-sort-changed = false

# Path to banned domain list file
check-banned-list =

# Auto-remove banned domains and commit
auto-banned-remove = false

# CI mode - exit with error code on failures
ci = false

# Auto rebase and retry if push fails (default: true).
# On failure fop runs 'git pull --rebase --autostash' and pushes again, which
# reapplies your stashed changes and can leave conflicts to resolve. Set false
# to be told the command to run instead of having it run for you.
rebase-on-fail = true

# Serialise FOP against a second FOP in the same repository (default: on).
# Set true to skip the lock, which is what a publish script does when it
# already holds .git/fop.lock itself.
no-repo-lock = false

# Commit every changed file rather than only the lists FOP manages.
# The pre-6.2.3 sweep, kept as a rollback.
commit-all = false
threads = 8                 # Worker threads; omit to size from the core count

# Mask URLs in commit messages: 1=[.], 2=(.), 3=space, 4=preserve subdomain dot, 5=Unicode lookalike
# github.com, gitlab.com, and codeberg.org (and subdomains) are always exempt so PR/issue links stay clickable.
commit-mask =

# If non-empty, --commit-mask only applies when git user.name matches one of these (case-insensitive).
commit-mask-users =

# Also mask bare hostnames (no http/https). Risks FP on filenames like config.toml.
commit-mask-bare = false

# Additional apex hosts (and subdomains) exempt from masking. Adds to the
# built-in github.com / gitlab.com / codeberg.org list. Use for self-hosted
# Gitea, Forgejo, or private GitLab instances.
commit-mask-exempt-hosts =

# Override the 'Commit successful:' URL template (placeholders: {base}, {sha}).
# Default is auto-detected per host: bitbucket.org gets {base}/commits/{sha},
# everything else gets {base}/commit/{sha}. Override here if your platform
# uses something different (e.g. cgit, trac, custom redirector).
commit-url-template =

# Suppress most output (for CI)
quiet = false

# Suppress the directory listing only, keeping the rest of the reporting
limited-quiet = false

# Users allowed to push directly when create-pr is enabled (comma-separated, case-insensitive)
direct-push-users =

# Predefined commit messages for arrow key selection (comma-separated)
# Use up/down arrows at commit prompt to cycle through these
history = A: ,P: ,M: Update,M: Cleanup,M: Sort,M: Adjust
```

A `.fopconfig` in the working directory travels with the repository, so it may not be yours: a pull request can add one. From there FOP ignores `git-binary`, ignores a `warning-output` outside the directory, and refuses an `output-diff` outside it. Set those on the command line, in `~/.fopconfig`, or with `--config-file`. Every other option applies as normal.

Command line arguments override config file settings.

### Per-File Overrides

Add `[filename]` sections to override settings for specific files:

```ini
# Global settings apply to all files
fix-typos = true

# Override settings for specific files
[adguard_base.txt]
parse-adguard = true

[hosts.txt]
localhost = true

[easylist.txt]
add-checksum = true
add-timestamp = true
```

Supported per-file options: `validate-checksum`, `validate-checksum-and-fix`, `add-sha256-checksum`, `min-rule-length`, `no-sort`, `alt-sort`, `parse-adguard`, `localhost`, `add-checksum`, `add-timestamp`, `no-ubo-convert`, `abp-convert`, `adguard-convert`, `convert-trusted`, `keep-empty-lines`, `ignore-dot-domains`, `fix-typos`, `ignore-line-minimum`, `no-drop-covered-domains`, `no-combine-has-text`, `sort-by-domain`.

### Commit Message URL Masking

`--commit-mask=N` defangs URLs in commit messages so they're stored in git history in a non-clickable form. Useful for filter-list maintainers who don't want third-party scrapers, search engines, or auto-linkers to follow URLs cited in commit messages. Masking happens **after** commit-message validation (so `A:`/`P:` prefixes still validate against the real URL) but **before** `git commit -m`, so the masked form is what lands in git.

#### Levels

Using `https://www.example.com/foo/bar.html` and `https://www.example.co.nz/foo` as inputs:

| Level | Style | `www.example.com/...` | `www.example.co.nz/foo` |
|---|---|---|---|
| 1 | `[.]` | `https://www[.]example[.]com/foo/bar.html` | `https://www[.]example[.]co[.]nz/foo` |
| 2 | `(.)` | `https://www(.)example(.)com/foo/bar.html` | `https://www(.)example(.)co(.)nz/foo` |
| 3 | space | `https://www example com/foo/bar.html` | `https://www example co nz/foo` |
| 4 | preserve subdomain dot | `https://www.example[.]com/foo/bar.html` | `https://www.example[.]co[.]nz/foo` |
| 5 | Unicode `․` (U+2024) | `https://www․example․com/foo/bar.html` | `https://www․example․co․nz/foo` |

Notes:
- **Path/query/fragment dots are never masked** (only host dots), so file extensions like `bar.html` and query values like `?t=1.2` stay readable.
- **Level 4** masks only the registrable domain plus eTLD ("eTLD+1"). Compound TLDs (`co.uk`, `co.nz`, `com.au`, `co.jp`, `com.ng`, `com.hk`, `co.il`, `com.vn`, etc. — ~25 country codes) are recognised so `example.co.uk` is treated as a 2-label TLD. Apex-only inputs (`example.com`, no subdomain) still defang the only dot.
- **Level 5** is the strongest defang: U+2024 is visually nearly identical to `.` but is not in IDNA UTS #46 normalization tables, so URLs containing it won't resolve in browsers, `curl`, or most parsers — even after copy/paste. Reviewers won't realise the link is dead until they try to click it.
- **Unknown levels** (0, 6, 99…) silently fall through to level 1.
- **Exempt hosts:** `github.com`, `gitlab.com`, `codeberg.org`, and any of their subdomains (`gist.github.com`, `docs.gitlab.com`, etc.) are never masked, so PR/issue links remain clickable on the hosting platform. Lookalike hosts like `notgitlab.com` or `evil.gitlab.com.attacker.com` still get masked. For self-hosted Gitea/Forgejo/GitLab, add your host with `--commit-mask-exempt-hosts=git.company.internal,...`.

#### Choosing a level

| When to use | Level |
|---|---|
| Maximum visibility ("clearly defanged") | 1, 2, or 3 |
| Want the host structure to remain readable, only break TLD | 4 |
| Want the URL to look real but stay broken (anti-scraper) | 5 |

#### Restricting masking by user

`--commit-mask-users=name1,name2,...` (or `commit-mask-users = ...` in config) gates masking on the current `git config user.name`. If the list is empty, masking applies to whoever runs fop. If the list is non-empty, only matching users (case-insensitive) get masking; everyone else commits with the original URL.

```ini
commit-mask = 4
commit-mask-users = fanboynz, ryanbr
```

#### Bare hostnames (`--commit-mask-bare`)

Off by default. When enabled, also matches hostnames without an `http(s)://` prefix (e.g. `forums.lanik.us` or `www.example.com.ng`). The matcher requires at least one dot and a 2+ letter final label, so version numbers like `1.2.3` are not matched. Filenames like `config.toml` **will** match — that's the documented false-positive cost of opting in. Scheme URLs still take priority where both forms appear, and the host-exempt list (`github.com`, `gitlab.com`) applies to bare matches too.

#### Display label

After a successful commit, fop prints `Commit message:` followed by what landed in git. If masking actually changed the message, the label becomes `Commit message (masked):` instead, so it's obvious the displayed text is the masked form.

```
Commit message (masked):  A: https://www.example[.]com/foo
Commit successful:        https://github.com/easylist/easylist/commit/abc1234
```

If `commit-mask` is unset, or every URL was github/gitlab (a no-op mask), the plain `Commit message:` label is shown.

## Platform Support

### Pre-built Binaries

| Platform | Binary | Optimization | Compatible Devices |
|----------|--------|--------------|-------------------|
| **Linux** | | | |
| x86_64 | `linux-x86_64` | Baseline + PGO | All 64-bit Intel/AMD |
| x86_64 | `linux-x86_64-v3` | AVX2 + PGO | Intel Haswell+ / AMD Excavator+ (~2015+) |
| x86 | `linux-x86_32` | Baseline | 32-bit systems, older hardware |
| ARM64 | `linux-arm64` | Baseline | Raspberry Pi 3/4/5, Orange Pi 3/4/5, all ARM64 |
| ARM64 | `linux-arm64-n1` | Neoverse N1 | Pi 5, Orange Pi 5, AWS Graviton2+, Ampere Altra |
| RISC-V | `linux-riscv64` | Baseline | SiFive, StarFive VisionFive 2, Milk-V |
| **macOS** | | | |
| Intel | `macos-x86_64` | Baseline | All Intel Macs |
| Apple Silicon | `macos-arm64` | Apple M1 | M1, M2, M3, M4, M5 Macs |
| **Windows** | | | |
| x86_64 | `windows-x86_64-msvc.exe` | MSVC + PGO | All 64-bit Windows. What `npm install` fetches |
| x86_64 | `windows-x86_64.exe` | Baseline | All 64-bit Windows. mingw, no PGO |
| x86_64 | `windows-x86_64-v3.exe` | AVX2 | Intel Haswell+ / AMD Excavator+ (~2015+) |
| x86 | `windows-x86_32.exe` | Baseline | 32-bit Windows |
| ARM64 | `windows-arm64-v2.exe` | Cortex-A78 | Surface Pro X, Snapdragon laptops |

### Which binary should I use?

**Linux x86_64:**
- Use the baseline. It is built with profile-guided optimisation, trained by
  sorting `test-lists/` so the profile reflects real filter lists, and it runs
  on every x86_64 CPU: PGO reorders and inlines, it adds no instructions.
- `-v3` adds AVX2 targeting on top of the same PGO, worth under 1% here and
  within measurement noise. The hot path is byte scanning, which `memchr`
  already dispatches to AVX2 at runtime whatever the build targets, so the
  flag only vectorises colder code. Take it if you want to measure it on your
  own lists.

**Windows x86_64:**
- Use `-msvc`, which is what `npm install` fetches. MSVC rather than mingw,
  with PGO, and a static CRT so it needs no `VCRUNTIME140.dll`.
- It is 10% faster than the mingw baseline and 295KB smaller, measured on a
  Windows runner over seven interleaved rounds of sorting `test-lists/`:
  median 1911ms against 2123ms, best 1762ms against 1986ms, and the output of
  the two is identical file for file. Roughly half of that is the toolchain
  and half the profile -- MSVC without a profile lands at 2006ms.
- The mingw `windows-x86_64.exe` and `-v3` builds are still published, and
  still work; they simply carry no PGO. rustup ships no profiler runtime for
  `x86_64-pc-windows-gnu`, so that target cannot be instrumented at all,
  which is why only the MSVC build can have a profile. Feeding it a profile
  collected on another host does work -- `-Cprofile-use` needs no runtime --
  but measured out at 1.5%, inside the noise, so it is not done.
- `-v3` adds AVX2 targeting to the mingw build, for the same negligible gain
  as on Linux.

**Linux ARM64 (Raspberry Pi / Orange Pi):**
- Use `linux-arm64` for Pi 3, Pi 4, Orange Pi 3/4, or if unsure
- Use `linux-arm64-n1` for Pi 5, Orange Pi 5, AWS Graviton2+ (~10-20% faster)

**npm install** downloads binaries that run on any CPU of their architecture -- baseline everywhere, except Windows x86_64 where it takes the MSVC+PGO build, which is equally portable and measurably faster. Optimized versions are available from [GitHub Releases](https://github.com/ryanbr/fop-rs/releases).

### Build Details

| Binary | Target | RUSTFLAGS |
|--------|--------|-----------|
| `linux-x86_64` | Native | `-Cprofile-use` (PGO) |
| `linux-x86_64-v3` | Native | `-C target-cpu=x86-64-v3 -Cprofile-use` (PGO) |
| `linux-x86_32` | `i686-unknown-linux-gnu` | - |
| `linux-arm64` | `aarch64-unknown-linux-gnu` | - |
| `linux-arm64-n1` | `aarch64-unknown-linux-gnu` | `-C target-cpu=neoverse-n1` |
| `linux-riscv64` | `riscv64gc-unknown-linux-gnu` | - |
| `macos-x86_64` | `x86_64-apple-darwin` | - |
| `macos-arm64` | `aarch64-apple-darwin` | `-C target-cpu=apple-m1` |
| `windows-x86_64.exe` | `x86_64-pc-windows-gnu` | - |
| `windows-x86_64-v3.exe` | `x86_64-pc-windows-gnu` | `-C target-cpu=x86-64-v3` |
| `windows-x86_64-msvc.exe` | `x86_64-pc-windows-msvc` | `-C target-feature=+crt-static -Cprofile-use` (PGO) |
| `windows-x86_32.exe` | `i686-pc-windows-gnu` | - |
| `windows-arm64-v2.exe` | `aarch64-pc-windows-msvc` | `-C target-cpu=cortex-a78` |


**Unsupported platform?**
FOP.rs builds from source on any platform with Rust 1.80+:
```bash
cargo build --release
```

## Migrating from Python FOP

This Rust version is a drop-in replacement for both `FOP.py` and `FOP-nocommit.py`:

| Python | Rust Equivalent |
|--------|-----------------|
| `python3 FOP.py` | `fop` |
| `python3 FOP-nocommit.py` | `fop --no-commit` or `fop -n` |

## Performance

The Rust version is significantly faster than Python FOP due to:
- Compiled native code
- Parallel file processing with Rayon
- Optimized regex handling
- Efficient memory management

## Windows PowerShell Note

If you see `UnauthorizedAccess` or `PSSecurityException` when running `fop` in PowerShell, run this once to fix permanently:
```powershell
Set-ExecutionPolicy RemoteSigned -Scope CurrentUser
```

Alternatively, use Git Bash, MINGW64, or WSL.

## Security Warnings

Pre-built binaries aren't code-signed, so your OS may show a warning on first run.

### macOS
If blocked by Gatekeeper ("cannot be opened because the developer cannot be verified"):
```bash
xattr -d com.apple.quarantine ./fop-mac
```

### Windows
If SmartScreen blocks the file:
1. Click "More info"
2. Click "Run anyway"

**Alternative:** Install via npm (`npm install -g fop-cli`) to avoid these warnings entirely.

## License

GPL-3.0 (same as original Python FOP)

## Credits

- Original Python FOP by Michael (EasyList project)
- Rust port maintains feature parity with Python version 3.9
