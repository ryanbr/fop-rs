# FOP-RS Project Guide

## Overview
FOP (Filter Orderer and Preener) - Rust CLI tool for sorting and cleaning ad-blocking filter lists. Multi-platform build pipeline publishes to npm with 12+ binary targets.

## Project Structure
```
fop-rs/
├── src/
│   ├── main.rs          # CLI entry, argument parsing, process_location()
│   ├── fop_sort.rs      # Core filter sorting/tidying logic
│   ├── fop_git.rs       # Git integration (commits, PRs, diffs)
│   ├── fop_typos.rs     # Typo detection and fixing
│   ├── fop_checksum.rs  # ABP checksum calculation and verification
│   ├── fop_datestamp.rs # Timestamp and version header management
│   └── tests.rs         # Unit tests for all modules
├── Cargo.toml           # Rust dependencies, version
├── package.json         # npm package config, version
├── install.js           # npm postinstall binary downloader, version
└── .github/workflows/
    └── npm-publish.yml  # Multi-platform build & release
```

## Build Commands
```bash
cargo build --release          # Build optimized binary
cargo clippy                   # Lint check (fix all warnings)
cargo test                     # Run all tests
cargo check                    # Quick syntax check
```

## Version Management
Three files must stay in sync:
- `Cargo.toml`: `version = "X.Y.Z"`
- `package.json`: `"version": "X.Y.Z"`
- `install.js`: `const VERSION = 'X.Y.Z'`

The npm-publish workflow handles this automatically via `npm version patch`.

## Code Patterns

### Preferred Style
```rust
// Use ahash instead of std (and Cow for zero-copy returns)
use ahash::AHashSet as HashSet;
use ahash::AHashMap as HashMap;
use std::borrow::Cow;

// Pre-allocate when size known
let mut vec = Vec::with_capacity(items.len());

// LazyLock for static regex
static PATTERN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"...").unwrap());

// Inline small hot functions
#[inline]
fn small_function() { }

// Prefer if let for single matches
if let Some(x) = option { } else { }

// Collapsible else-if (clippy will warn)
if a {
} else if b {  // NOT: } else { if b {
}
```

// Use Cow<str> to avoid allocation when returning unchanged input
fn process(input: &str) -> Cow<'_, str> {
    if no_change { Cow::Borrowed(input) } else { Cow::Owned(modified) }
}
```

### Avoid
- `HashMap`/`HashSet` from std (use ahash)
- Unnecessary `.clone()` or `.to_string()` calls (use `Cow<str>` on hot paths)
- `unwrap()` on user input (use proper error handling)
- Nested `else { if }` blocks

## Common Tasks

### Adding a CLI argument
1. Add field to `Args` struct (~line 110 in main.rs)
2. Add default in `Args::parse()` (~line 365)
3. Add CLI parsing in match block (~line 370-460)
4. Add config file support if needed (~line 362)
5. Pass through to `process_location()` if needed
6. Update `print_help()` and `print_config()`
7. Update README.md
8. Add tests in tests.rs if applicable

### Adding a config option
1. Add to `Args` struct
2. Add `parse_bool()` or `parse_list()` call in config loading
3. Document in README.md under Configuration File

### Modifying commit validation
- Edit `check_comment()` in fop_git.rs (~line 277)
- `COMMIT_PATTERN` regex is at line 250
- `valid_url()` validates URLs for A:/P: commits
- Add tests in `test_check_comment()` in tests.rs

### Modifying banned domain detection
- `check_banned_domain()` in fop_sort.rs - main check
- `extract_banned_domain()` - parses domain from rule
- CI mode diff scanning in main.rs (~line 1353)

## Commit Message Format
When `no-msg-check = false`:
| Prefix | Requires | Example |
|--------|----------|---------|
| `A:` | URL | `A: https://github.com/easylist/easylist/issues/123` |
| `P:` | URL | `P: https://forums.lanik.us/viewtopic.php?t=1234` |
| `M:` | Text | `M: Update filters` |

## Config File (.fopconfig)
Located in working directory or home directory.

Key options:
```ini
no-commit = false           # Skip git prompts
no-msg-check = false        # Skip commit validation
check-banned-list = file    # Banned domain list path
ignorefiles = .json,.bak    # Files to skip
history = M: Update,M: Sort # Arrow-key commit history
ci = false                  # CI mode (exit codes)
```

## CI Mode (--ci flag)
- Scans git diff for banned domains (not full files)
- Compares against `origin/master` (PR) or `HEAD~1` (push)
- Respects `ignorefiles` from config
- Exits with code 1 if banned domains found
- Used in GitHub Actions for PR/push checks

## Testing

### Running Tests
```bash
cargo test                     # Run all tests
cargo test test_name           # Run specific test
cargo test -- --nocapture      # Show println! output
```

### Test File Structure (src/tests.rs)
Tests are organized by module:
- **Main.rs tests**: `test_valid_url`, `test_tld_only`, `test_check_comment`, `test_localhost_pattern`
- **fop_sort.rs tests**: `test_remove_unnecessary_wildcards`, `test_convert_ubo_options`, `test_filter_tidy`, `test_sort_domains`
- **Element tidy tests**: Attribute selectors, `*:not()`, `*:has()` preservation
- **:has-text() merge tests**: Combining rules with same base selector

### Adding New Tests
```rust
#[test]
fn test_feature_name() {
    // Arrange
    let input = "...";
    
    // Act
    let result = function_under_test(input);
    
    // Assert
    assert!(result.contains("expected"), "Error message: {}", result);
}
```

### Test Coverage Areas
- URL validation (`valid_url`)
- Commit message format (`check_comment`)
- Filter tidying (`filter_tidy`, `element_tidy`)
- Domain sorting (`sort_domains`)
- Wildcard removal (`remove_unnecessary_wildcards`)
- uBO option conversion (`convert_ubo_options`)
- :has-text() rule merging (`combine_has_text_rules`)
- CSS selector preservation (attribute selectors, combinators)

## Local Testing

### Basic
```bash
cargo build --release
./target/release/fop --no-commit /path/to/filters
./target/release/fop --help
./target/release/fop --show-config
```

### Benchmark
```bash
./target/release/fop --benchmark /path/to/easylist
```
One untimed warm-up, then 5 timed runs (`--benchmark=N` for N); reports median/min/max time and lines/sec, MB/sec, ms/file from the median, with the thread count. Times the sort only: no diff, and files are left untouched.

### CI simulation
```bash
./target/release/fop --no-commit --check-banned-list=banned.txt --ci .
```

### Copy to easylist for testing
```bash
cp target/release/fop ~/easylist/fop-linux
```

## Key Functions Reference

| Function | File | Purpose |
|----------|------|---------|
| `main()` | main.rs | Entry point, arg parsing |
| `process_location()` | main.rs | Process a directory |
| `fop_sort()` | fop_sort.rs | Sort/tidy filter file |
| `check_banned_domain()` | fop_sort.rs | Check rule against banned list |
| `extract_banned_domain()` | fop_sort.rs | Parse domain from filter |
| `commit_changes()` | fop_git.rs | Git commit flow |
| `check_comment()` | fop_git.rs | Validate commit message |
| `read_input()` | fop_git.rs | Readline with history |
| `element_tidy()` | fop_sort.rs | Tidy cosmetic rules |
| `filter_tidy()` | fop_sort.rs | Tidy network rules |
| `remove_unnecessary_wildcards()` | fop_sort.rs | Strip leading/trailing wildcards |
| `combine_filters()` | fop_sort.rs | Merge rules with same selector |
| `combine_has_text_rules()` | fop_sort.rs | Merge :has-text() rules |
| `add_checksum()` | fop_checksum.rs | Calculate and insert ABP checksum |
| `verify_checksum()` | fop_checksum.rs | Validate existing checksum |
| `add_sha256_checksum()` | fop_checksum.rs | Insert/refresh the `! SHA256:` header (runs before `add_checksum`) |
| `verify_sha256()` | fop_checksum.rs | Validate the `! SHA256:` header, where present |
| `add_timestamp()` | fop_datestamp.rs | Update Last Modified header |

## Dependencies
- `rayon` - Parallel processing
- `ahash` - Fast hashing
- `regex` - Pattern matching
- `walkdir` - Directory traversal
- `owo-colors` - Terminal colors
- `rustyline` - Readline/history support
- `base64` - ABP checksum encoding
- `md5` - ABP checksum calculation
- `hmac-sha256` - `! SHA256:` header (zero-dependency; `sha2` pulls in eight crates)
- `similar` - Diff output generation
- `urlencoding` - PR URL encoding

## Troubleshooting

### "cannot find value `args` in this scope"
You're inside `process_location()` - use the function parameter name, not `args`.

### Clippy warnings
Always fix clippy warnings before committing. Run `cargo clippy --fix` for auto-fixes.

### Version mismatch
If npm install gets wrong version, check all three files are in sync:
```bash
grep -E '"version"|^version|const VERSION' package.json Cargo.toml install.js
```

### Test failures
Run specific test with output:
```bash
cargo test test_name -- --nocapture
```

## Release Process
0. Optional: trigger it with `dry_run` set to build every binary and upload the
   artifacts without bumping the version, tagging, releasing or publishing.
   Worth doing after any change to the build matrix -- the version bump is
   pushed before the Windows and macOS jobs run, so a failure there burns a
   version number.
1. Trigger "Manual Publish" workflow in GitHub Actions
2. Workflow bumps version, builds all platforms, publishes to npm
3. Creates GitHub release with binaries
