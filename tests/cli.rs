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
