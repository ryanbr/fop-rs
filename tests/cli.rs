//! End-to-end checks that run the built binary.
//!
//! Some behaviour lives in `main.rs`'s own wiring -- which file a named option
//! resolves to, which passes open -- and cannot be reached from the unit tests
//! in `src/tests.rs`, because the code is inside `process_location` and its
//! closures. Mutations there survived a suite that otherwise covers the
//! helpers they call, so the wiring gets checked here instead, by running FOP
//! the way a list maintainer does.

use std::path::Path;
use std::process::Command;

fn fop() -> Command {
    Command::new(env!("CARGO_BIN_EXE_fop"))
}

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("fop-cli-{}-{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_list(dir: &Path, name: &str, title: &str) {
    std::fs::write(
        dir.join(name),
        format!("[Adblock Plus 2.0]\n! Title: {}\n! Last modified: 1 Jan 2020 00:00 UTC\nb.com##.ad\na.com##.ad\n", title),
    )
    .unwrap();
}

fn third_line(dir: &Path, name: &str) -> String {
    std::fs::read_to_string(dir.join(name))
        .unwrap()
        .lines()
        .nth(2)
        .unwrap_or_default()
        .to_string()
}

/// Naming one file for `--add-timestamp=` must stamp that file and no other.
/// It used to stamp every sorted file: the flag became a single global bool,
/// true as soon as anything was named, and an unnamed file given a fresh
/// timestamp is published with a checksum for its previous text.
#[test]
fn naming_one_file_for_a_timestamp_leaves_the_others_alone() {
    let dir = scratch("ts");
    write_list(&dir, "named.txt", "named");
    write_list(&dir, "other.txt", "other");

    let out = fop()
        .current_dir(&dir)
        .arg("--no-commit")
        .arg("--add-timestamp=named.txt")
        .arg(".")
        .output()
        .expect("failed to run fop");
    assert!(out.status.success(), "fop failed: {}", String::from_utf8_lossy(&out.stderr));

    assert!(
        third_line(&dir, "named.txt") != "! Last modified: 1 Jan 2020 00:00 UTC",
        "the named file was not stamped"
    );
    assert_eq!(
        third_line(&dir, "other.txt"),
        "! Last modified: 1 Jan 2020 00:00 UTC",
        "an unnamed file was stamped"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A `[filename]` section asking for `add-checksum` has to be honoured on its
/// own. The pass that writes checksums only opened for a file named on the
/// command line, so a file with both options came out with a fresh
/// `! Last modified` and a checksum for the text before it.
#[test]
fn a_file_section_alone_produces_a_valid_checksum() {
    let dir = scratch("cs");
    std::fs::write(
        dir.join("l.txt"),
        "[Adblock Plus 2.0]\n! Checksum: AAAA\n! Title: t\n! Last modified: 1 Jan 2020 00:00 UTC\nb.com##.ad\na.com##.ad\n",
    )
    .unwrap();
    std::fs::write(
        dir.join(".fopconfig"),
        "no-commit = true\n\n[l.txt]\nadd-checksum = true\nadd-timestamp = true\n",
    )
    .unwrap();

    // From inside the directory: `.fopconfig` is found relative to the
    // current directory, not to the path being sorted.
    let sorted = fop()
        .current_dir(&dir)
        .arg("--no-commit")
        .arg(".")
        .output()
        .expect("failed to run fop");
    assert!(sorted.status.success());
    let log = format!("{}{}", String::from_utf8_lossy(&sorted.stderr), String::from_utf8_lossy(&sorted.stdout));
    assert!(
        !log.contains("Checksum not updated"),
        "advised adding a setting the file already has: {}",
        log
    );

    let check = fop()
        .current_dir(&dir)
        .arg("--no-commit")
        .arg("--validate-checksum=l.txt")
        .output()
        .expect("failed to run fop");
    assert!(
        check.status.success(),
        "checksum did not validate after one run: {}",
        String::from_utf8_lossy(&check.stdout)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The order the passes run in, which the unit tests cannot reach: they pin
/// that writing the SHA header after the checksum invalidates it, but nothing
/// stops the two passes in `main.rs` being reordered. One real run with both
/// flags has to leave both headers valid.
#[test]
fn both_checksum_headers_are_valid_after_one_run() {
    let dir = scratch("sha256-order");
    std::fs::write(
        dir.join("l.txt"),
        "[Adblock Plus 2.0]\n! Title: t\nb.com##.ad\na.com##.ad\n",
    )
    .unwrap();

    let run = fop()
        .current_dir(&dir)
        .arg("--no-commit")
        .arg("--add-sha256-checksum=l.txt")
        .arg("--add-checksum=l.txt")
        .arg(".")
        .output()
        .expect("failed to run fop");
    assert!(run.status.success());

    let body = std::fs::read_to_string(dir.join("l.txt")).unwrap();
    assert!(body.contains("! SHA256: "), "no SHA256 header: {}", body);
    assert!(body.contains("! Checksum: "), "no checksum: {}", body);

    // Both, in one run, with no second invocation to settle them.
    let check = fop()
        .current_dir(&dir)
        .arg("--no-commit")
        .arg("--validate-checksum=l.txt")
        .output()
        .expect("failed to run fop");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&check.stdout),
        String::from_utf8_lossy(&check.stderr)
    );
    assert!(check.status.success(), "did not validate: {}", log);
    assert!(log.contains("Checksum OK"), "checksum not reported: {}", log);
    assert!(log.contains("SHA256 OK"), "SHA256 not reported: {}", log);

    // A changed rule leaves both stale; and-fix repairs both in one pass.
    std::fs::write(
        dir.join("l.txt"),
        format!("{}c.com##.ad\n", body),
    )
    .unwrap();
    let fixed = fop()
        .current_dir(&dir)
        .arg("--no-commit")
        .arg("--validate-checksum-and-fix=l.txt")
        .arg(".")
        .output()
        .expect("failed to run fop");
    assert!(fixed.status.success());
    let after = fop()
        .current_dir(&dir)
        .arg("--no-commit")
        .arg("--validate-checksum=l.txt")
        .output()
        .expect("failed to run fop");
    assert!(
        after.status.success(),
        "and-fix left the file invalid: {}{}",
        String::from_utf8_lossy(&after.stdout),
        String::from_utf8_lossy(&after.stderr)
    );

    let _ = std::fs::remove_dir_all(&dir);
}

/// A list carrying `! SHA256:` that is sorted without the flag publishes a
/// digest for the text before the sort. The sort already warned about the ABP
/// checksum in that position; the SHA header needs the same warning, and
/// nothing else in a run would mention it.
#[test]
fn a_stale_sha256_header_is_warned_about_like_the_checksum() {
    let dir = scratch("sha256-stale-warning");
    let list = dir.join("l.txt");
    std::fs::write(&list, "[Adblock Plus 2.0]\n! Title: t\nb.com##.ad\na.com##.ad\n").unwrap();
    let run = |args: &[&str]| -> String {
        let mut c = fop();
        c.current_dir(&dir).arg("--no-commit");
        for a in args {
            c.arg(a);
        }
        let out = c.arg(".").output().expect("failed to run fop");
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    };

    run(&["--add-sha256-checksum=l.txt", "--add-checksum=l.txt"]);

    // Sorted with neither flag: both headers go stale, both are reported.
    std::fs::write(
        &list,
        format!("{}zz.com##.ad\n", std::fs::read_to_string(&list).unwrap()),
    )
    .unwrap();
    let neither = run(&[]);
    assert!(neither.contains("Checksum not updated"), "{}", neither);
    assert!(neither.contains("SHA256 not updated"), "{}", neither);

    // The hole this closes: the checksum is refreshed, the SHA is not, and
    // only the SHA warning should fire.
    std::fs::write(
        &list,
        format!("{}yy.com##.ad\n", std::fs::read_to_string(&list).unwrap()),
    )
    .unwrap();
    let md5_only = run(&["--add-checksum=l.txt"]);
    assert!(
        md5_only.contains("SHA256 not updated"),
        "a stale SHA256 header went unreported: {}",
        md5_only
    );
    assert!(!md5_only.contains("Checksum not updated"), "{}", md5_only);

    // Both asked for: nothing to warn about.
    std::fs::write(
        &list,
        format!("{}xx.com##.ad\n", std::fs::read_to_string(&list).unwrap()),
    )
    .unwrap();
    let both = run(&["--add-sha256-checksum=l.txt", "--add-checksum=l.txt"]);
    assert!(!both.contains("not updated"), "warned anyway: {}", both);

    // A list with only the ABP checksum must never draw the SHA warning:
    // the two conditions have to test their own header, not merely fire
    // together.
    let plain_dir = scratch("sha256-md5-only");
    let plain = plain_dir.join("p.txt");
    std::fs::write(&plain, "[Adblock Plus 2.0]\n! Title: p\nb.com##.ad\na.com##.ad\n").unwrap();
    let run_plain = |args: &[&str]| -> String {
        let mut c = fop();
        c.current_dir(&plain_dir).arg("--no-commit");
        for a in args {
            c.arg(a);
        }
        let out = c.arg(".").output().expect("failed to run fop");
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    };
    run_plain(&["--add-checksum=p.txt"]);
    std::fs::write(
        &plain,
        format!("{}qq.com##.ad\n", std::fs::read_to_string(&plain).unwrap()),
    )
    .unwrap();
    let md5_header_only = run_plain(&[]);
    assert!(
        md5_header_only.contains("Checksum not updated"),
        "{}",
        md5_header_only
    );
    assert!(
        !md5_header_only.contains("SHA256 not updated"),
        "warned about a header the list does not have: {}",
        md5_header_only
    );
    let _ = std::fs::remove_dir_all(&plain_dir);

    // And the per-file form suppresses it just as the global flag does.
    std::fs::write(dir.join(".fopconfig"), "[l.txt]\nadd-sha256-checksum = true\nadd-checksum = true\n").unwrap();
    std::fs::write(
        &list,
        format!("{}ww.com##.ad\n", std::fs::read_to_string(&list).unwrap()),
    )
    .unwrap();
    let per_file = run(&[]);
    assert!(
        !per_file.contains("not updated"),
        "the [l.txt] section did not suppress it: {}",
        per_file
    );

    let _ = std::fs::remove_dir_all(&dir);
}

/// The four ways the two headers can stand relative to each other, and what
/// `and-fix` does with each. The mixed cases are not symmetric: corrupting
/// the ABP line leaves the SHA valid, because the SHA covers neither header,
/// while corrupting the SHA line breaks both, because the ABP digest covers
/// it. So "ABP valid, SHA stale" is reachable only by refreshing the ABP
/// checksum afterwards -- the case that neither digest catches on its own.
#[test]
fn mixed_validity_between_the_two_headers_is_reported_per_header() {
    // A list already in FOP's order, so a run rewrites nothing and the only
    // changes to the file are the ones each case makes on purpose.
    let seed = |name: &str| -> (std::path::PathBuf, std::path::PathBuf) {
        let dir = scratch(name);
        let list = dir.join("l.txt");
        std::fs::write(&list, "[Adblock Plus 2.0]\n! Title: t\na.com##.ad\nb.com##.ad\n").unwrap();
        (dir, list)
    };
    let run = |dir: &std::path::Path, args: &[&str]| -> (bool, String) {
        let mut c = fop();
        c.current_dir(dir).arg("--no-commit");
        for a in args {
            c.arg(a);
        }
        let out = c.arg(".").output().expect("failed to run fop");
        (
            out.status.success(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            ),
        )
    };
    let write_both = |dir: &std::path::Path| {
        run(dir, &["--add-sha256-checksum=l.txt", "--add-checksum=l.txt"]);
    };
    let corrupt = |list: &std::path::Path, from: &str, to: &str| {
        let body = std::fs::read_to_string(list).unwrap().replace(from, to);
        std::fs::write(list, body).unwrap();
    };

    // Both valid.
    let (dir, _) = seed("mix-both-ok");
    write_both(&dir);
    let (ok, log) = run(&dir, &["--validate-checksum=l.txt"]);
    assert!(ok, "{}", log);
    assert!(log.contains("Checksum OK") && log.contains("SHA256 OK"), "{}", log);
    let _ = std::fs::remove_dir_all(&dir);

    // ABP checksum wrong, SHA untouched and still valid.
    let (dir, list) = seed("mix-md5-bad");
    write_both(&dir);
    corrupt(&list, "! Checksum: ", "! Checksum: X");
    let (ok, log) = run(&dir, &["--validate-checksum=l.txt"]);
    assert!(!ok, "a wrong ABP checksum passed: {}", log);
    assert!(log.contains("Checksum FAILED"), "{}", log);
    assert!(
        log.contains("SHA256 OK"),
        "the SHA should not care about the ABP line: {}",
        log
    );
    let (_, fix) = run(&dir, &["--validate-checksum-and-fix=l.txt"]);
    let (ok, after) = run(&dir, &["--validate-checksum=l.txt"]);
    assert!(ok, "and-fix left it invalid: {}{}", fix, after);
    let _ = std::fs::remove_dir_all(&dir);

    // SHA stale while the ABP checksum was refreshed over it. Repairing the
    // SHA then invalidates the ABP digest, which the pass after it has to
    // notice -- the whole reason the SHA goes first.
    let (dir, list) = seed("mix-sha-stale");
    write_both(&dir);
    corrupt(&list, "! SHA256: ", "! SHA256: 0");
    run(&dir, &["--add-checksum=l.txt"]);
    let (ok, log) = run(&dir, &["--validate-checksum=l.txt"]);
    assert!(!ok, "a stale SHA header passed: {}", log);
    assert!(log.contains("Checksum OK"), "{}", log);
    assert!(log.contains("SHA256 FAILED"), "{}", log);
    let (_, fix) = run(&dir, &["--validate-checksum-and-fix=l.txt"]);
    assert!(
        fix.contains("Checksum INVALID"),
        "repairing the SHA left the ABP checksum stale and unnoticed: {}",
        fix
    );
    let (ok, after) = run(&dir, &["--validate-checksum=l.txt"]);
    assert!(ok, "and-fix left it invalid: {}{}", fix, after);
    let _ = std::fs::remove_dir_all(&dir);

    // SHA line corrupted and nothing refreshed: both are wrong, since the ABP
    // digest covers that line. Restoring the SHA restores the bytes the ABP
    // checksum was computed over, so by the time it is checked it is valid.
    let (dir, list) = seed("mix-both-bad");
    write_both(&dir);
    corrupt(&list, "! SHA256: ", "! SHA256: 0");
    let (ok, log) = run(&dir, &["--validate-checksum=l.txt"]);
    assert!(!ok, "{}", log);
    assert!(log.contains("Checksum FAILED"), "tampering with the SHA line should break the ABP checksum: {}", log);
    assert!(log.contains("SHA256 FAILED"), "{}", log);
    let (_, fix) = run(&dir, &["--validate-checksum-and-fix=l.txt"]);
    let (ok, after) = run(&dir, &["--validate-checksum=l.txt"]);
    assert!(ok, "and-fix left it invalid: {}{}", fix, after);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A checksum line whose value merely *ends* with the correct digest. The
/// guard against a needless rewrite asked whether the line ended with the
/// computed checksum, so a stray leading character -- a bad edit, a merge
/// artifact -- answered yes: FOP reported the checksum invalid, said it was
/// fixing it, and wrote nothing. The two validate modes disagreed about the
/// same file.
#[test]
fn a_checksum_line_ending_with_the_right_digest_is_still_repaired() {
    let dir = scratch("checksum-endswith");
    let list = dir.join("l.txt");
    std::fs::write(&list, "[Adblock Plus 2.0]\n! Title: t\na.com##.ad\nb.com##.ad\n").unwrap();
    let run = |args: &[&str]| -> (bool, String) {
        let mut c = fop();
        c.current_dir(&dir).arg("--no-commit");
        for a in args {
            c.arg(a);
        }
        let out = c.arg(".").output().expect("failed to run fop");
        (
            out.status.success(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            ),
        )
    };
    let header = |l: &std::path::Path| -> String {
        std::fs::read_to_string(l)
            .unwrap()
            .lines()
            .find(|x| x.contains("Checksum:"))
            .unwrap_or_default()
            .to_string()
    };

    run(&["--add-checksum=l.txt"]);
    let good = header(&list);

    // One character in front of an otherwise correct digest.
    std::fs::write(
        &list,
        std::fs::read_to_string(&list)
            .unwrap()
            .replace("! Checksum: ", "! Checksum: X"),
    )
    .unwrap();
    let (ok, log) = run(&["--validate-checksum=l.txt"]);
    assert!(!ok, "a corrupted checksum passed validation: {}", log);

    let (_, fix) = run(&["--validate-checksum-and-fix=l.txt"]);
    assert_eq!(
        header(&list),
        good,
        "and-fix reported the checksum invalid and left it that way: {}",
        fix
    );
    let (ok, after) = run(&["--validate-checksum=l.txt"]);
    assert!(ok, "{}{}", fix, after);

    // And a file whose checksum is already right is still not rewritten, so
    // the fix does not make every run dirty the tree.
    let before = std::fs::read_to_string(&list).unwrap();
    run(&["--add-checksum=l.txt"]);
    assert_eq!(
        before,
        std::fs::read_to_string(&list).unwrap(),
        "a correct checksum was rewritten anyway"
    );

    // Nor is a correct checksum written in a different shape rewritten into
    // the canonical one. Hosts-style lists use `# checksum:` and some lists
    // omit the space, and churning those on every run would put a line in
    // every maintainer's diff for nothing.
    std::fs::write(
        &list,
        std::fs::read_to_string(&list)
            .unwrap()
            .replace("! Checksum: ", "!Checksum: "),
    )
    .unwrap();
    let spaced = std::fs::read_to_string(&list).unwrap();
    run(&["--add-checksum=l.txt"]);
    assert_eq!(
        spaced,
        std::fs::read_to_string(&list).unwrap(),
        "a correct checksum in a different shape was rewritten"
    );
    let (ok, log) = run(&["--validate-checksum=l.txt"]);
    assert!(ok, "the unspaced form stopped validating: {}", log);

    let _ = std::fs::remove_dir_all(&dir);
}

/// `--check-file` validates and repairs the file it was given. The repair
/// pass lives in the directory walk, which this mode never enters, so
/// `--validate-checksum-and-fix=` reported a checksum invalid and left it
/// that way. Reporting happened to work, but only because `locations` falls
/// back to the working directory and the walk found the file again -- which
/// also meant every verdict was printed twice.
#[test]
fn check_file_validates_and_repairs_the_file_it_was_given() {
    let dir = scratch("check-file-validate");
    let list = dir.join("l.txt");
    let seed = || {
        std::fs::write(&list, "[Adblock Plus 2.0]\n! Title: t\na.com##.ad\nb.com##.ad\n").unwrap();
        let mut c = fop();
        c.current_dir(&dir)
            .arg("--no-commit")
            .arg("--check-file=l.txt")
            .arg("--add-sha256-checksum=l.txt")
            .arg("--add-checksum=l.txt")
            .output()
            .expect("failed to run fop");
    };
    let run = |args: &[&str]| -> (bool, String) {
        let mut c = fop();
        c.current_dir(&dir).arg("--no-commit").arg("--check-file=l.txt");
        for a in args {
            c.arg(a);
        }
        let out = c.output().expect("failed to run fop");
        (
            out.status.success(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            ),
        )
    };

    // Each verdict once, not twice.
    seed();
    let (ok, log) = run(&["--validate-checksum=l.txt"]);
    assert!(ok, "{}", log);
    assert_eq!(
        log.matches("Checksum OK").count(),
        1,
        "the verdict was printed more than once: {}",
        log
    );
    assert_eq!(log.matches("SHA256 OK").count(), 1, "{}", log);

    // A bad checksum fails the run, as it does on a directory.
    seed();
    let body = std::fs::read_to_string(&list).unwrap().replace("! Checksum: ", "! Checksum: X");
    std::fs::write(&list, body).unwrap();
    let (ok, log) = run(&["--validate-checksum=l.txt"]);
    assert!(!ok, "a corrupted checksum passed under --check-file: {}", log);
    assert!(log.contains("Checksum FAILED"), "{}", log);

    // And the repair pass runs, which it did not before.
    seed();
    let body = std::fs::read_to_string(&list).unwrap().replace("! SHA256: ", "! SHA256: 0");
    std::fs::write(&list, body).unwrap();
    run(&["--add-checksum=l.txt"]);
    let (_, fix) = run(&["--validate-checksum-and-fix=l.txt"]);
    assert!(fix.contains("SHA256 INVALID"), "{}", fix);
    let (ok, after) = run(&["--validate-checksum=l.txt"]);
    assert!(
        ok,
        "--check-file left the file invalid after and-fix: {}{}",
        fix, after
    );

    let _ = std::fs::remove_dir_all(&dir);
}

/// `validate-checksum` and `validate-checksum-and-fix` in `.fopconfig`, in
/// both forms the other checksum settings have: a global list of files, and a
/// `[filename]` section. The flags were command-line only, so a repo could
/// not keep its checking in the config the way it keeps `add-checksum`.
#[test]
fn the_validate_settings_work_from_the_config_file() {
    let dir = scratch("validate-config");
    let list = dir.join("l.txt");
    let config = dir.join(".fopconfig");
    let prep = || {
        std::fs::write(&list, "[Adblock Plus 2.0]\n! Title: t\na.com##.ad\nb.com##.ad\n").unwrap();
        std::fs::write(&config, "add-sha256-checksum = l.txt\nadd-checksum = l.txt\n").unwrap();
        let mut c = fop();
        c.current_dir(&dir)
            .arg("--no-commit")
            .arg(".")
            .output()
            .expect("failed to run fop");
        // One character in front of the digest: wrong, and not repaired by
        // the ends_with guard this used to slip past.
        let body = std::fs::read_to_string(&list)
            .unwrap()
            .replace("! Checksum: ", "! Checksum: X");
        std::fs::write(&list, body).unwrap();
    };
    let run = || -> (bool, String) {
        let out = fop()
            .current_dir(&dir)
            .arg("--no-commit")
            .arg(".")
            .output()
            .expect("failed to run fop");
        (
            out.status.success(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            ),
        )
    };

    // Global list form.
    prep();
    std::fs::write(&config, "validate-checksum = l.txt\n").unwrap();
    let (ok, log) = run();
    assert!(!ok, "the config key did not fail the run: {}", log);
    assert!(log.contains("Checksum FAILED"), "{}", log);
    assert!(log.contains("SHA256 OK"), "both headers should be reported: {}", log);

    // `[filename]` section form.
    prep();
    std::fs::write(&config, "[l.txt]\nvalidate-checksum = true\n").unwrap();
    let (ok, log) = run();
    assert!(!ok, "the per-file key did not fail the run: {}", log);
    assert!(log.contains("Checksum FAILED"), "{}", log);

    // A list the settings do not name is left alone.
    prep();
    std::fs::write(&config, "validate-checksum = other.txt\n").unwrap();
    let (ok, log) = run();
    assert!(ok, "validated a file it was not asked about: {}", log);
    assert!(!log.contains("Checksum FAILED"), "{}", log);

    // And the repair form, from a section.
    prep();
    std::fs::write(&config, "[l.txt]\nvalidate-checksum-and-fix = true\n").unwrap();
    let (_, fix) = run();
    assert!(fix.contains("Checksum INVALID"), "{}", fix);
    std::fs::write(&config, "validate-checksum = l.txt\n").unwrap();
    let (ok, after) = run();
    assert!(ok, "and-fix from the config left it invalid: {}{}", fix, after);

    let _ = std::fs::remove_dir_all(&dir);
}

/// Writing the SHA header rewrites the file, and the ABP checksum covers that
/// line, so `--add-sha256-checksum=` alone on a list that carries a checksum
/// leaves it stale. The sort's own warning cannot see this: that one fires
/// when the sort rewrote the file, and this pass runs after it. Unwarned, the
/// list published with a checksum that no longer validated.
#[test]
fn a_sha_only_run_warns_that_it_staled_the_checksum() {
    let dir = scratch("sha-staled-checksum");
    let list = dir.join("l.txt");
    let run = |args: &[&str]| -> String {
        let mut c = fop();
        c.current_dir(&dir).arg("--no-commit");
        for a in args {
            c.arg(a);
        }
        let out = c.arg(".").output().expect("failed to run fop");
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    };
    let seed = |with_checksum: bool| {
        std::fs::write(&list, "[Adblock Plus 2.0]\n! Title: t\na.com##.ad\nb.com##.ad\n").unwrap();
        if with_checksum {
            run(&["--add-checksum=l.txt"]);
        }
    };

    // The case: a checksum is there, only the SHA header is asked for.
    seed(true);
    let log = run(&["--add-sha256-checksum=l.txt"]);
    assert!(
        log.contains("Checksum not updated"),
        "no warning that the checksum went stale: {}",
        log
    );
    let mut c = fop();
    let out = c
        .current_dir(&dir)
        .arg("--no-commit")
        .arg("--validate-checksum=l.txt")
        .arg(".")
        .output()
        .unwrap();
    assert!(!out.status.success(), "the checksum should now be stale");

    // Both asked for: nothing is left behind, so nothing to warn about.
    seed(true);
    let both = run(&["--add-sha256-checksum=l.txt", "--add-checksum=l.txt"]);
    assert!(!both.contains("Checksum not updated"), "{}", both);

    // No checksum in the file: there is nothing to stale.
    seed(false);
    let none = run(&["--add-sha256-checksum=l.txt"]);
    assert!(!none.contains("Checksum not updated"), "{}", none);

    // A run that changes nothing must not warn either.
    seed(true);
    run(&["--add-sha256-checksum=l.txt", "--add-checksum=l.txt"]);
    let settled = run(&["--add-sha256-checksum=l.txt"]);
    assert!(
        !settled.contains("Checksum not updated"),
        "warned on a run that rewrote nothing: {}",
        settled
    );

    let _ = std::fs::remove_dir_all(&dir);
}

/// A value-taking option typed without its value says what it needs.
/// `--add-sha256-checksum` on its own answered `Unknown option`, one line
/// after `--help` had printed that very option -- a message that reads as a
/// contradiction and sends you looking for a typo that is not there.
#[test]
fn a_value_option_without_its_value_says_what_it_needs() {
    let dir = scratch("bare-value-option");
    std::fs::write(dir.join("l.txt"), "[Adblock Plus 2.0]\n! Title: t\na.com##.ad\n").unwrap();
    let run = |arg: &str| -> String {
        let out = fop()
            .current_dir(&dir)
            .arg("--no-commit")
            .arg(arg)
            .arg(".")
            .output()
            .expect("failed to run fop");
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    };

    for opt in [
        "--add-sha256-checksum",
        "--add-checksum",
        "--validate-checksum",
        "--add-timestamp",
    ] {
        let log = run(opt);
        assert!(
            log.contains("needs a value"),
            "{} still answers as if it did not exist: {}",
            opt,
            log
        );
        assert!(
            !log.contains("Unknown option"),
            "{} is a known option: {}",
            opt,
            log
        );
    }

    // An option that really does not exist still says so.
    let bogus = run("--no-such-option");
    assert!(bogus.contains("Unknown option"), "{}", bogus);
    assert!(!bogus.contains("needs a value"), "{}", bogus);

    // And the `=` form is untouched.
    let ok = fop()
        .current_dir(&dir)
        .arg("--no-commit")
        .arg("--add-sha256-checksum=l.txt")
        .arg(".")
        .output()
        .unwrap();
    assert!(ok.status.success());
    assert!(std::fs::read_to_string(dir.join("l.txt")).unwrap().contains("! SHA256: "));

    let _ = std::fs::remove_dir_all(&dir);
}

/// `--add-checksum=` with nothing after it covers every file -- the empty
/// entry matches any path -- and workflows in the wild rely on it. The SHA
/// option filtered its empty entry away and so did nothing at all, and the
/// `validate-*` config keys had the same gap against their command-line
/// forms. Sibling options have to mean the same thing by the same spelling.
#[test]
fn an_empty_file_list_covers_every_file() {
    let dir = scratch("empty-file-list");
    let seed = || {
        std::fs::write(dir.join("one.txt"), "[Adblock Plus 2.0]\n! Title: a\na.com##.ad\n").unwrap();
        std::fs::write(dir.join("two.txt"), "[Adblock Plus 2.0]\n! Title: b\nb.com##.ad\n").unwrap();
        let _ = std::fs::remove_file(dir.join(".fopconfig"));
    };
    let run = |args: &[&str]| {
        let mut c = fop();
        c.current_dir(&dir).arg("--no-commit");
        for a in args {
            c.arg(a);
        }
        c.arg(".").output().expect("failed to run fop");
    };
    let count = |name: &str, header: &str| -> usize {
        std::fs::read_to_string(dir.join(name))
            .unwrap()
            .lines()
            .filter(|l| l.starts_with(header))
            .count()
    };

    // The established option, for the behaviour being matched.
    seed();
    run(&["--add-checksum="]);
    assert_eq!(count("one.txt", "! Checksum:"), 1);
    assert_eq!(count("two.txt", "! Checksum:"), 1, "the empty list missed a file");

    // The SHA option, by the same spelling.
    seed();
    run(&["--add-sha256-checksum="]);
    assert_eq!(count("one.txt", "! SHA256:"), 1, "an empty list wrote nothing");
    assert_eq!(count("two.txt", "! SHA256:"), 1, "an empty list wrote nothing");

    // A config key present but empty covers NOTHING, unlike the command
    // line. The documented example config lists these keys empty as
    // placeholders; read as "every file" it wrote a checksum into every list
    // in the tree, and with `validate-checksum =` beside it failed the run.
    seed();
    std::fs::write(
        dir.join(".fopconfig"),
        "add-checksum =\nadd-sha256-checksum =\nvalidate-checksum =\nadd-timestamp =\n",
    )
    .unwrap();
    let out = {
        let mut c = fop();
        c.current_dir(&dir).arg("--no-commit").arg(".").output().unwrap()
    };
    assert!(out.status.success(), "empty placeholder keys failed the run");
    assert_eq!(count("one.txt", "! SHA256:"), 0, "an empty config key wrote anyway");
    assert_eq!(count("one.txt", "! Checksum:"), 0, "an empty config key wrote anyway");
    assert_eq!(count("two.txt", "! Checksum:"), 0, "an empty config key wrote anyway");

    // A named file in the config still works.
    seed();
    std::fs::write(dir.join(".fopconfig"), "add-sha256-checksum = one.txt\n").unwrap();
    run(&[]);
    assert_eq!(count("one.txt", "! SHA256:"), 1, "a named config key wrote nothing");
    assert_eq!(count("two.txt", "! SHA256:"), 0);

    // A trailing comma names one file, not every file.
    seed();
    run(&["--add-checksum=one.txt,"]);
    assert_eq!(count("one.txt", "! Checksum:"), 1);
    assert_eq!(
        count("two.txt", "! Checksum:"),
        0,
        "a trailing comma widened one file to the whole tree"
    );

    // A named file still scopes to that file.
    seed();
    run(&["--add-sha256-checksum=one.txt"]);
    assert_eq!(count("one.txt", "! SHA256:"), 1);
    assert_eq!(count("two.txt", "! SHA256:"), 0, "a named file leaked to another");

    // And an absent key covers nothing.
    seed();
    std::fs::write(dir.join(".fopconfig"), "quiet = false\n").unwrap();
    run(&[]);
    assert_eq!(count("one.txt", "! SHA256:"), 0);
    assert_eq!(count("one.txt", "! Checksum:"), 0);

    let _ = std::fs::remove_dir_all(&dir);
}
