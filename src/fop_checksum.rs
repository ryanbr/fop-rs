//! Adblock Plus checksum support
//!
//! Calculates and inserts/updates `! Checksum: <base64-md5>` in filter list headers.
//! Uses the standard ABP format: MD5 of normalized content, Base64 without padding.

use std::fs;
use std::io;
use std::path::Path;
use owo_colors::OwoColorize;

use base64::{engine::general_purpose::STANDARD, Engine};
use md5::Context;

/// Whether the line carries the SHA-256 digest FOP writes beside the ABP one.
///
/// Deliberately not named `Checksum-SHA256`: Adblock Plus's reference
/// validator extracts the list's checksum with
/// `^\s*!\s*checksum[\s\-:]+([\w\+/=]+).*\n`, which matches
/// `! Checksum-SHA256: ...` and would take `SHA256` as the list's checksum
/// when that line comes first -- failing validation on an otherwise correct
/// list. A header whose first word is not `checksum` is invisible to that
/// regex.
#[inline]
pub(crate) fn is_sha256_line(line: &str) -> bool {
    let trimmed = line.trim();
    if let Some(rest) = trimmed.strip_prefix('!').or_else(|| trimmed.strip_prefix('#')) {
        let rb = rest.trim_start().as_bytes();
        rb.len() >= 7 && rb[..6].eq_ignore_ascii_case(b"sha256") && matches!(rb[6], b':' | b' ')
    } else {
        false
    }
}

/// SHA-256 of the list's rules, hex, for a tool that wants a modern digest.
///
/// Normalised as the ABP checksum is -- carriage returns dropped, runs of
/// newlines collapsed -- and computed over the file without either header
/// line, so it describes the rules rather than the other digest. The ABP
/// checksum, by contrast, is computed over the file *including* this line,
/// because the reference validator's `normalize()` strips only
/// `checksum\s*:` lines and would otherwise disagree. That is why this pass
/// runs first and the MD5 pass after it.
fn calculate_sha256(data: &str) -> String {
    let mut hasher = hmac_sha256::Hash::new();
    let mut prev_newline = false;
    for line in data.split_inclusive('\n') {
        let bare = line.trim_end_matches(['\n', '\r']);
        if is_checksum_line(bare) || is_sha256_line(bare) {
            continue;
        }
        let b = bare.as_bytes();
        // The overwhelmingly common line holds no carriage return once its
        // ending is trimmed, and goes to the hasher as one slice. Filtering
        // every line through `chars()` into a `String` first cost an
        // allocation per line -- 1.4M of them on a 29MB list -- and ran at
        // 180 MB/s against the 302 MB/s this manages.
        //
        // Buffering the pieces into a reusable 64KB block and updating in
        // chunks reaches 355 MB/s, and one update over the whole file would
        // give 526 MB/s, so roughly a third is still lost to feeding the
        // hasher a line at a time. Neither is worth taking: the gain is 15ms
        // on a 29MB list and about 5ms over the easylist tree, against a
        // buffer whose missed flush would silently publish a wrong digest.
        match memchr::memchr(b'\r', b) {
            None => {
                if b.is_empty() && prev_newline {
                    continue;
                }
                if prev_newline {
                    hasher.update(b"\n");
                }
                hasher.update(b);
            }
            // A carriage return inside the line: hash the pieces between the
            // returns, still without building a filtered copy.
            Some(first) => {
                if b.iter().all(|c| *c == b'\r') && prev_newline {
                    continue;
                }
                if prev_newline {
                    hasher.update(b"\n");
                }
                hasher.update(&b[..first]);
                let mut i = first + 1;
                while i < b.len() {
                    match memchr::memchr(b'\r', &b[i..]) {
                        None => {
                            hasher.update(&b[i..]);
                            break;
                        }
                        Some(off) => {
                            hasher.update(&b[i..i + off]);
                            i += off + 1;
                        }
                    }
                }
            }
        }
        prev_newline = true;
    }

    // One allocation of the exact size, rather than a `format!` per byte.
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}


/// Check if line is a checksum line (case-insensitive)
#[inline]
pub(crate) fn is_checksum_line(line: &str) -> bool {
    let trimmed = line.trim();
    if let Some(rest) = trimmed.strip_prefix('!').or_else(|| trimmed.strip_prefix('#')) {
        let rest = rest.trim_start();
        // Compare bytes: `rest` is arbitrary list content, so slicing the
        // `&str` at byte 8 panics on a non-ASCII comment (e.g. `! 日本語です`).
        let rb = rest.as_bytes();
        rb.len() >= 8 && rb[..8].eq_ignore_ascii_case(b"checksum")
    } else {
        false
    }
}

/// Calculate ABP-compatible checksum: MD5 of normalized content, Base64 without padding.
/// Normalization: remove \r, collapse consecutive \n.
/// Matches Perl: `$data =~ s/\r//g; $data =~ s/\n+/\n/g; md5_base64(encode_utf8($data))`
#[inline]
fn calculate_checksum(data: &str) -> String {
    let mut hasher = Context::new();
    let mut prev_newline = false;

    // Everything between one `\r` or `\n` and the next passes through
    // untouched, so it goes to the hasher as one slice: `memchr2` finds the
    // next of the two bytes without looking at the rest. Feeding md5 a byte at
    // a time instead halved its throughput -- 367 MB/s against the 693 MB/s it
    // manages on slices, measured over the 163 files of the easylist tree.
    let bytes = data.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match memchr::memchr2(b'\r', b'\n', &bytes[i..]) {
            // No ending left: the rest of the file is one slice.
            None => {
                hasher.consume(&bytes[i..]);
                break;
            }
            // Already on one of the two.
            Some(0) => {}
            Some(offset) => {
                hasher.consume(&bytes[i..i + offset]);
                prev_newline = false;
                i += offset;
            }
        }
        // A `\r` is dropped and leaves `prev_newline` as it was, so `\r\n\r\n`
        // still collapses to one `\n`.
        if bytes[i] == b'\r' {
            i += 1;
            continue;
        }
        if !prev_newline {
            hasher.consume(b"\n");
            prev_newline = true;
        }
        i += 1;
    }

    let digest = hasher.finalize();
    let mut encoded = STANDARD.encode(digest.0);
    // Remove trailing '=' padding
    while encoded.ends_with('=') {
        encoded.pop();
    }
    encoded
}

/// The text a checksum is taken over: every line but the checksum line, with
/// a final newline only if the file has one. ABP's reference script hashes
/// the file as it stands, so a list that does not end in a newline must not
/// gain one here: always appending one made FOP compute a different checksum
/// from every other validator for such a file. (A file FOP has sorted always
/// ends in one, so this bites when checking a list FOP did not write.)
fn hash_input(content: &str, lines: &[&str]) -> String {
    let mut data = lines.iter().copied().filter(|line| !is_checksum_line(line)).collect::<Vec<_>>().join("\n");
    if content.ends_with('\n') {
        data.push('\n');
    }
    data
}

/// Result of checksum verification
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChecksumResult {
    /// Checksum matches
    Valid,
    /// Checksum doesn't match (expected, found)
    Invalid { expected: String, found: String },
    /// No checksum line in file
    Missing,
}

/// Verify the `! SHA256:` header, where the list carries one.
///
/// Reported separately from the ABP checksum rather than folded into it: a
/// list without the header is not wrong, it simply has nothing to check, and
/// `Missing` has to mean that rather than a failure. Note that a tampered
/// SHA256 line already fails the ABP checksum, since the MD5 covers this
/// line -- this catches the other case, a header left stale while the MD5 was
/// refreshed.
/// Read `filename` and verify the `! SHA256:` header.
pub fn verify_sha256(filename: &Path) -> io::Result<ChecksumResult> {
    Ok(verify_sha256_in(&fs::read_to_string(filename)?))
}

/// Verify the `! SHA256:` header in content already read.
///
/// Separate from the wrapper so one read can answer for both headers:
/// reading the file once per header costs a syscall per list, and
/// leaves the two verdicts describing whatever each read happened to
/// see rather than the same bytes.
pub fn verify_sha256_in(content: &str) -> ChecksumResult {
    if content.is_empty() {
        return ChecksumResult::Missing;
    }
    let found = content
        .lines()
        .find(|line| is_sha256_line(line))
        .and_then(|line| line.split(':').nth(1))
        .map(|v| v.trim().to_ascii_lowercase());
    let Some(found) = found else {
        return ChecksumResult::Missing;
    };
    let expected = calculate_sha256(content);
    if found == expected {
        ChecksumResult::Valid
    } else {
        ChecksumResult::Invalid { expected, found }
    }
}

/// Verify checksum in a filter list file.
/// Returns the verification result without modifying the file.
/// Read `filename` and verify the ABP checksum.
pub fn verify_checksum(filename: &Path) -> io::Result<ChecksumResult> {
    Ok(verify_checksum_in(&fs::read_to_string(filename)?))
}

/// Verify the ABP checksum in content already read.
///
/// Separate from the wrapper so one read can answer for both headers:
/// reading the file once per header costs a syscall per list, and
/// leaves the two verdicts describing whatever each read happened to
/// see rather than the same bytes.
pub fn verify_checksum_in(content: &str) -> ChecksumResult {
    if content.is_empty() {
        return ChecksumResult::Missing;
    }

    let lines: Vec<&str> = content.lines().collect();

    // Find existing checksum
    let found_checksum = lines.iter()
        .find(|line| is_checksum_line(line))
        .and_then(|line| line.split(':').nth(1))
        .map(|s| s.trim().to_string());

    let Some(found) = found_checksum else {
        return ChecksumResult::Missing;
    };

    // Calculate expected checksum
    let expected = calculate_checksum(&hash_input(content, &lines));

    if expected == found {
        ChecksumResult::Valid
    } else {
        ChecksumResult::Invalid { expected, found }
    }
}

/// Add or update checksum in a filter list file.
/// - `use_hash`: if true, use `#` prefix (for localhost/hosts files), otherwise `!`
///
/// Returns `Ok(None)` if the file was unchanged (checksum already correct),
/// or `Ok(Some(checksum))` with the written checksum if the file was modified.
/// Write or refresh the `! SHA256:` header in a list.
///
/// Runs before `add_checksum` where both are asked for: the ABP checksum
/// covers this line, so it has to be settled first or the MD5 goes stale the
/// moment this one changes.
pub fn add_sha256_checksum(
    filename: &Path,
    use_hash: bool,
    quiet: bool,
    no_color: bool,
) -> io::Result<Option<String>> {
    let content = fs::read_to_string(filename)?;
    if content.is_empty() {
        return Ok(None);
    }
    let line_ending = if content.contains("\r\n") { "\r\n" } else { "\n" };
    let prefix = if use_hash { "#" } else { "!" };
    let digest = calculate_sha256(&content);
    let new_line = format!("{} SHA256: {}", prefix, digest);

    let lines: Vec<&str> = content.lines().collect();
    let existing = lines.iter().position(|l| is_sha256_line(l));
    let header_count = lines.iter().filter(|l| is_sha256_line(l)).count();
    // Settled only when there is exactly one and it already says this. A
    // second header is work to do even when the first one is right: left
    // alone it keeps a digest that answers for nothing, and `verify_sha256`
    // reads the first line and would call the file valid with the stale one
    // still in it. The ABP side has always collapsed its duplicates; this
    // matches it rather than leaving the two headers behaving differently.
    if let Some(idx) = existing {
        if header_count == 1 && lines[idx] == new_line {
            return Ok(None);
        }
    }

    let mut out: Vec<String> = Vec::with_capacity(lines.len() + 1);
    match existing {
        Some(idx) => {
            for (i, line) in lines.iter().enumerate() {
                if i == idx {
                    out.push(new_line.clone());
                } else if !is_sha256_line(line) {
                    out.push((*line).to_string());
                }
            }
        }
        None => {
            // After the first line, where the ABP checksum goes, so the two
            // sit together under the `[Adblock Plus 2.0]` marker.
            for (i, line) in lines.iter().enumerate() {
                out.push((*line).to_string());
                if i == 0 {
                    out.push(new_line.clone());
                }
            }
            if lines.is_empty() {
                out.push(new_line.clone());
            }
        }
    }
    let mut text = out.join(line_ending);
    if content.ends_with('\n') {
        text.push_str(line_ending);
    }
    fs::write(filename, text)?;
    if !quiet && header_count > 1 {
        println!(
            "Dropped {} extra SHA256 line(s) from {}",
            header_count - 1,
            filename.display()
        );
    }
    if !quiet {
        use owo_colors::OwoColorize;
        if no_color {
            println!("SHA256: {} {}", digest, filename.display());
        } else {
            println!("{} {} {}", "SHA256:".purple().bold(), digest.white().bold(), filename.display());
        }
    }
    Ok(Some(digest))
}

pub fn add_checksum(filename: &Path, use_hash: bool, quiet: bool, no_color: bool) -> io::Result<Option<String>> {
    let content = fs::read_to_string(filename)?;
    if content.is_empty() {
        return Ok(None);
    }

    // Detect line ending from file
    let line_ending = if content.contains("\r\n") { "\r\n" } else { "\n" };
    let prefix = if use_hash { "#" } else { "!" };

    // Split into lines, find existing checksum line index
    let lines: Vec<&str> = content.lines().collect();
    let line_count = lines.len();
    let checksum_idx = lines.iter().position(|line| is_checksum_line(line));
    let checksum_lines = lines.iter().filter(|line| is_checksum_line(line)).count();

    // Extract old checksum for display
    let old_checksum: Option<String> = checksum_idx.and_then(|idx| {
        lines[idx].split(':')
            .nth(1)
            .map(|s| s.trim().to_string())
    });

    // Build content without checksum for hashing
    let mut without_checksum: Vec<&str> = Vec::with_capacity(line_count);
    without_checksum.extend(lines.iter()
        .copied()
        .filter(|line| !is_checksum_line(line)));

    let checksum = calculate_checksum(&hash_input(&content, &lines));
    let checksum_line = format!("{} Checksum: {}", prefix, checksum);

    // Check if checksum would be unchanged. A second checksum line is itself
    // something to put right, so a file holding one is not left alone however
    // correct the first reads.
    if let Some(_idx) = checksum_idx {
        // The value, compared exactly, rather than asking whether the line
        // ends with it. A line whose value merely ends with the right digest
        // -- `! Checksum: Xw7dGp...` for a correct `w7dGp...`, a stray
        // character from a bad edit or a merge -- answered yes here, so FOP
        // reported the checksum invalid, said it was fixing it, and wrote
        // nothing. `--validate-checksum` and `--validate-checksum-and-fix`
        // disagreed about the same file. Spacing variants still settle
        // without a write, because the value is extracted and trimmed.
        if checksum_lines == 1 && old_checksum.as_deref() == Some(checksum.as_str()) {
            return Ok(None);
        }
    }

    // Build result - either replace existing or insert new
    let result_lines: Vec<String> = if let Some(idx) = checksum_idx {
        // The checksum goes back where the first one was, and any further
        // checksum lines go: a list carries one checksum, and a second line
        // left behind is a wrong one left behind, which validators and
        // readers alike have to guess about. `idx` indexes the filtered list
        // too, every line before the first checksum line being kept.
        let mut result: Vec<String> = Vec::with_capacity(without_checksum.len() + 1);
        result.extend(without_checksum[..idx].iter().map(|line| line.to_string()));
        result.push(checksum_line.clone());
        result.extend(without_checksum[idx..].iter().map(|line| line.to_string()));
        result
    } else {
        // Insert checksum after line 1 (matches Perl: $data =~ s/(\r?\n)/$1! Checksum: $checksum$1/)
        let mut result: Vec<String> = Vec::with_capacity(without_checksum.len() + 1);
        for (i, line) in without_checksum.iter().enumerate() {
            result.push(line.to_string());
            if i == 0 {
                result.push(checksum_line.clone());
            }
        }
        result
    };

    let mut result = result_lines.join(line_ending);
    if content.ends_with('\n') || content.ends_with("\r\n") {
        result.push_str(line_ending);
    }

    // Only write if changed
    if result == content {
        return Ok(None);
    }

    fs::write(filename, &result)?;

    if !quiet && checksum_lines > 1 {
        println!(
            "Dropped {} extra checksum line(s) from {}",
            checksum_lines - 1,
            filename.display()
        );
    }

    if !quiet {
        if no_color {
            if let Some(ref old) = old_checksum {
                println!("Checksum: {} -> {} {}", old, checksum, filename.display());
            } else {
                println!("Checksum: {} {}", checksum, filename.display());
            }
        } else if let Some(ref old) = old_checksum {
            println!("{} {} -> {} {}", "Checksum:".bold(), old.red(), checksum.green(), filename.display());
        } else {
            println!("{} {} {}", "Checksum:".bold(), checksum.green(), filename.display());
        }
    }

    Ok(Some(checksum))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_checksum_line() {
        assert!(is_checksum_line("! Checksum: abc123"));
        assert!(is_checksum_line("!Checksum: abc123"));
        assert!(is_checksum_line("# checksum: abc123"));
        assert!(!is_checksum_line("! Title: EasyList"));
        assert!(!is_checksum_line("||example.com^"));
        // Non-ASCII comments must not panic: slicing the &str at byte 8 used
        // to land mid-character. These run over every line of every list.
        assert!(!is_checksum_line("! \u{65e5}\u{672c}\u{8a9e}\u{3067}\u{3059}"));
        assert!(!is_checksum_line("! \u{421}\u{43f}\u{438}\u{441}\u{43e}\u{43a}"));
        assert!(!is_checksum_line("# \u{4f8b}\u{4f8b}\u{4f8b}"));
        assert!(!is_checksum_line("! \u{1f600}\u{1f600}\u{1f600}"));
    }

    /// A list file in the temp dir, removed on drop.
    struct TempList(std::path::PathBuf);

    impl TempList {
        fn new(name: &str, content: &str) -> Self {
            let path = std::env::temp_dir()
                .join(format!("fop-test-checksum-{}-{}", std::process::id(), name));
            fs::write(&path, content).unwrap();
            TempList(path)
        }

        fn read(&self) -> String {
            fs::read_to_string(&self.0).unwrap()
        }
    }

    impl Drop for TempList {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    // Expected values come from an independent implementation of the ABP
    // algorithm (Python: strip \r, collapse \n+, MD5, Base64, strip `=`),
    // not from this code.
    const TEST_LIST: &str = "[Adblock Plus 2.0]\n! Title: Test\n||example.com^\n##.ad\n";
    const TEST_LIST_CHECKSUM: &str = "VcaUCVKDkdNs7YZ5nP756Q";

    #[test]
    fn test_chunked_normalization_matches_a_byte_at_a_time_reference() {
        // The hasher is fed slices between line endings rather than single
        // bytes, which is a rewrite of the normalization, not of the hash. The
        // loop it replaced is the reference, and the inputs are built from the
        // three bytes that decide anything, in every short arrangement plus
        // longer pseudo-random ones -- `\r` runs, `\n` runs and the awkward
        // seams between them, which is where a chunked walk can slip.
        fn reference(data: &str) -> String {
            let mut hasher = Context::new();
            let mut prev_newline = false;
            for byte in data.bytes() {
                match byte {
                    b'\r' => continue,
                    b'\n' if prev_newline => continue,
                    b'\n' => {
                        hasher.consume(b"\n");
                        prev_newline = true;
                    }
                    _ => {
                        hasher.consume([byte]);
                        prev_newline = false;
                    }
                }
            }
            let digest = hasher.finalize();
            let mut encoded = STANDARD.encode(digest.0);
            while encoded.ends_with('=') {
                encoded.pop();
            }
            encoded
        }

        // Every string of up to five bytes drawn from {a, \r, \n}: 363 of
        // them, which covers every seam a chunk boundary can land on.
        let alphabet = *b"a\r\n";
        let mut cases: Vec<String> = Vec::new();
        for len in 0..=5usize {
            for n in 0..3usize.pow(len as u32) {
                let mut word = Vec::with_capacity(len);
                let mut n = n;
                for _ in 0..len {
                    word.push(alphabet[n % 3]);
                    n /= 3;
                }
                cases.push(String::from_utf8(word).unwrap());
            }
        }
        // Longer ones from a fixed seed, so a failure is reproducible.
        let mut state = 0x2545_F491_4F6C_DD1Du64;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        for _ in 0..200 {
            let len = (next() % 400) as usize;
            let word: Vec<u8> = (0..len).map(|_| alphabet[(next() % 3) as usize]).collect();
            cases.push(String::from_utf8(word).unwrap());
        }
        for case in &cases {
            assert_eq!(
                calculate_checksum(case),
                reference(case),
                "normalization differs on {:?}",
                case
            );
        }
    }

    #[test]
    fn test_calculate_checksum_known_answers() {
        assert_eq!(calculate_checksum(""), "1B2M2Y8AsgTpgAmY7PhCfg");
        assert_eq!(calculate_checksum("abc\n"), "C+6JsHokjifIP8PVlRITwQ");
        assert_eq!(calculate_checksum(TEST_LIST), TEST_LIST_CHECKSUM);
        // Hashed as UTF-8 bytes
        assert_eq!(calculate_checksum("! Titel: \u{dc}bersicht\n||b\u{fc}cher.de^\n"),
                   "ml87H+wtk36O23mwspnPaQ");
    }

    #[test]
    fn test_calculate_checksum_normalization() {
        // \r is dropped and blank lines collapse, so line endings and
        // blank-line edits never change the checksum
        let crlf = "[Adblock Plus 2.0]\r\n! Title: Test\r\n||example.com^\r\n##.ad\r\n";
        let blanks = "[Adblock Plus 2.0]\n\n\n! Title: Test\n||example.com^\n\r\n\n##.ad\n\n";
        assert_eq!(calculate_checksum(crlf), TEST_LIST_CHECKSUM);
        assert_eq!(calculate_checksum(blanks), TEST_LIST_CHECKSUM);
        // Any other change does
        assert_ne!(calculate_checksum("[Adblock Plus 2.0]\n! Title: Test\n||example.com^\n##.ads\n"),
                   TEST_LIST_CHECKSUM);
        // Unpadded: MD5 is 16 bytes, so Base64 would end in `==`
        assert_eq!(TEST_LIST_CHECKSUM.len(), 22);
    }

    #[test]
    fn test_add_checksum_inserts_after_header() {
        let list = TempList::new("insert", TEST_LIST);
        assert_eq!(add_checksum(&list.0, false, true, true).unwrap(),
                   Some(TEST_LIST_CHECKSUM.to_string()));
        assert_eq!(list.read(), format!(
            "[Adblock Plus 2.0]\n! Checksum: {}\n! Title: Test\n||example.com^\n##.ad\n",
            TEST_LIST_CHECKSUM));
        assert_eq!(verify_checksum(&list.0).unwrap(), ChecksumResult::Valid);

        // Idempotent: a correct checksum leaves the file alone
        let before = list.read();
        assert_eq!(add_checksum(&list.0, false, true, true).unwrap(), None);
        assert_eq!(list.read(), before);
    }


    #[test]
    fn test_add_checksum_leaves_one_checksum_line() {
        // A list carries a single checksum. Two of them is malformed, and
        // updating the first used to leave the second behind -- a wrong
        // checksum still sitting in a file FOP had just written.
        let two = "[Adblock Plus 2.0]\n! Checksum: AAAAAAAAAAAAAAAAAAAAAA\n! Title: Test\n\
                   ! Checksum: BBBBBBBBBBBBBBBBBBBBBB\n||example.com^\n##.ad\n";
        let list = TempList::new("twolines", two);
        assert_eq!(add_checksum(&list.0, false, true, true).unwrap(),
                   Some(TEST_LIST_CHECKSUM.to_string()));
        // One line, where the first one was
        assert_eq!(list.read(), format!(
            "[Adblock Plus 2.0]\n! Checksum: {}\n! Title: Test\n||example.com^\n##.ad\n",
            TEST_LIST_CHECKSUM));
        assert_eq!(list.read().lines().filter(|l| is_checksum_line(l)).count(), 1);
        assert_eq!(verify_checksum(&list.0).unwrap(), ChecksumResult::Valid);
        // ... and the second pass has nothing left to do
        assert_eq!(add_checksum(&list.0, false, true, true).unwrap(), None);
    }

    #[test]
    fn test_add_checksum_drops_a_duplicate_under_a_correct_first_line() {
        // The early return reads the first checksum line, which here is
        // already right: the duplicate below it is the only thing wrong, so
        // returning early would leave the file as it found it.
        let with_dup = format!(
            "[Adblock Plus 2.0]\n! Checksum: {}\n! Title: Test\n||example.com^\n\
             ! Checksum: BBBBBBBBBBBBBBBBBBBBBB\n##.ad\n",
            TEST_LIST_CHECKSUM);
        let list = TempList::new("dupunderright", &with_dup);
        assert_eq!(add_checksum(&list.0, false, true, true).unwrap(),
                   Some(TEST_LIST_CHECKSUM.to_string()));
        assert_eq!(list.read(), format!(
            "[Adblock Plus 2.0]\n! Checksum: {}\n! Title: Test\n||example.com^\n##.ad\n",
            TEST_LIST_CHECKSUM));
        assert_eq!(verify_checksum(&list.0).unwrap(), ChecksumResult::Valid);
    }

    #[test]
    fn test_add_checksum_drops_a_duplicate_on_the_last_line() {
        // The filtered list is shorter than the file, so the position the
        // checksum goes back to has to be read off the filtered one
        let trailing = "[Adblock Plus 2.0]\n! Checksum: AAAAAAAAAAAAAAAAAAAAAA\n! Title: Test\n\
                        ||example.com^\n##.ad\n! Checksum: BBBBBBBBBBBBBBBBBBBBBB\n";
        let list = TempList::new("duplast", trailing);
        assert_eq!(add_checksum(&list.0, false, true, true).unwrap(),
                   Some(TEST_LIST_CHECKSUM.to_string()));
        assert_eq!(list.read(), format!(
            "[Adblock Plus 2.0]\n! Checksum: {}\n! Title: Test\n||example.com^\n##.ad\n",
            TEST_LIST_CHECKSUM));
        assert_eq!(verify_checksum(&list.0).unwrap(), ChecksumResult::Valid);
    }

    #[test]
    fn test_add_checksum_replaces_stale_in_place() {
        let list = TempList::new("stale",
            "[Adblock Plus 2.0]\n! Title: Test\n! Checksum: staleValue\n||example.com^\n##.ad\n");
        assert_eq!(verify_checksum(&list.0).unwrap(), ChecksumResult::Invalid {
            expected: TEST_LIST_CHECKSUM.to_string(),
            found: "staleValue".to_string(),
        });
        assert_eq!(add_checksum(&list.0, false, true, true).unwrap(),
                   Some(TEST_LIST_CHECKSUM.to_string()));
        // Same position, not moved to line 2
        assert_eq!(list.read(), format!(
            "[Adblock Plus 2.0]\n! Title: Test\n! Checksum: {}\n||example.com^\n##.ad\n",
            TEST_LIST_CHECKSUM));
        assert_eq!(verify_checksum(&list.0).unwrap(), ChecksumResult::Valid);
    }

    #[test]
    fn test_add_checksum_keeps_line_endings_and_prefix() {
        // CRLF file, hosts-style `#` prefix, no trailing newline
        let list = TempList::new("crlf", "# Title: Hosts\r\n127.0.0.1 ads.example.com");
        let checksum = add_checksum(&list.0, true, true, true).unwrap().unwrap();
        // Hashed as it stands, with no final newline added: the value ABP's
        // reference script gives (computed independently, in Python)
        assert_eq!(checksum, "opaLG1lG3vOLJjQn+N7r3w");
        assert_eq!(list.read(),
                   format!("# Title: Hosts\r\n# Checksum: {}\r\n127.0.0.1 ads.example.com", checksum));
        assert_eq!(verify_checksum(&list.0).unwrap(), ChecksumResult::Valid);
    }

    #[test]
    fn test_checksum_without_final_newline() {
        // A list that does not end in a newline is hashed without one, as
        // ABP's reference script hashes it. FOP used to add one, and so
        // computed a different checksum from every other validator for such
        // a list -- eyeo's end this way.
        const NO_NEWLINE: &str = "[Adblock Plus 2.0]\n! Title: Test\n||example.com^\n##.ad";
        const EXPECTED: &str = "yArEfXVS5Hk0RGpWNLHs4Q"; // independent Python oracle
        assert_ne!(EXPECTED, TEST_LIST_CHECKSUM, "the final newline must count");

        let list = TempList::new("nonewline-verify", &format!(
            "[Adblock Plus 2.0]\n! Checksum: {}\n! Title: Test\n||example.com^\n##.ad", EXPECTED));
        assert_eq!(verify_checksum(&list.0).unwrap(), ChecksumResult::Valid);

        let list = TempList::new("nonewline-add", NO_NEWLINE);
        assert_eq!(add_checksum(&list.0, false, true, true).unwrap(), Some(EXPECTED.to_string()));
        assert!(!list.read().ends_with('\n'), "final newline added");
        assert_eq!(verify_checksum(&list.0).unwrap(), ChecksumResult::Valid);
    }

    #[test]
    fn test_verify_checksum_detects_edits() {
        let list = TempList::new("edit", TEST_LIST);
        add_checksum(&list.0, false, true, true).unwrap();
        fs::write(&list.0, list.read().replace("##.ad", "##.ads")).unwrap();
        assert!(matches!(verify_checksum(&list.0).unwrap(),
                         ChecksumResult::Invalid { found, .. } if found == TEST_LIST_CHECKSUM));

        // Blank-line and line-ending changes are not edits
        fs::write(&list.0, format!(
            "[Adblock Plus 2.0]\r\n! Checksum: {}\r\n\r\n! Title: Test\r\n||example.com^\r\n##.ad\r\n",
            TEST_LIST_CHECKSUM)).unwrap();
        assert_eq!(verify_checksum(&list.0).unwrap(), ChecksumResult::Valid);
    }

    #[test]
    fn test_checksum_missing_and_empty() {
        let list = TempList::new("missing", TEST_LIST);
        assert_eq!(verify_checksum(&list.0).unwrap(), ChecksumResult::Missing);

        let empty = TempList::new("empty", "");
        assert_eq!(verify_checksum(&empty.0).unwrap(), ChecksumResult::Missing);
        assert_eq!(add_checksum(&empty.0, false, true, true).unwrap(), None);
        assert_eq!(empty.read(), "");
    }
}

