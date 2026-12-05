# Changelog

All notable changes to FOP (Filter Orderer and Preener) are documented in this file.

## [Unreleased]

- `--add-sha256-checksum=FILES` writes a `! SHA256:` header beside the ABP
  checksum, for tooling that wants a modern digest of a list. It is an
  addition, not a replacement: the `! Checksum:` line stays MD5, because that
  is what Adblock Plus validates, and the two are independent -- the flag
  works with `--add-checksum=` or without it. `add-sha256-checksum` in
  `.fopconfig`, globally or under a `[filename]` section.

  The header is `! SHA256:` rather than the more obvious
  `! Checksum-SHA256:`, and that is not cosmetic. Adblock Plus pulls a list's
  checksum out with `^\s*!\s*checksum[\s\-:]+([\w\+/=]+)`, which matches
  `! Checksum-SHA256:` too and takes `SHA256` as the checksum when that line
  comes first -- failing an otherwise correct list. A header whose first word
  is not `checksum` is invisible to that regex.

  The SHA pass runs before the checksum pass for a related reason: the
  reference validator strips only `checksum:` lines before hashing, so the
  MD5 is computed over a file that still contains this header. Written the
  other way round, the checksum describes the file as it was. One upshot is
  that tampering with the SHA line already breaks the ABP checksum.

- Fixed: a `.fopconfig` key that names no files now covers no files. The
  documented example config lists `add-checksum =`, `add-timestamp =`,
  `validate-checksum =` and the rest empty, as placeholders -- and an empty
  value was read as "every file", because the empty entry matches any path.
  Copying the documented example therefore wrote a checksum into every list
  in the tree, and once `validate-checksum =` was beside it, failed the run
  outright. Typing `--add-checksum=` on the command line is an act and still
  covers everything, which published workflows rely on; leaving a key empty
  in a config is the absence of one.

- Fixed: a trailing comma in a file list named one file, not every file.
  `--add-checksum=easylist.txt,` split into `easylist.txt` and an empty
  entry, and the empty entry matched every path, so one named list quietly
  became the whole tree. A typo away in any config.

  Both readings now live in one place, so the command line and the config
  file cannot drift apart again -- which is how `add-sha256-checksum` and the
  `validate-*` keys came to mean the opposite of their own flags.

- An option that takes a value, typed without one, says so. All 30 of them
  answered `Unknown option: --add-sha256-checksum` -- one line after `--help`
  had printed that very option, so the message read as a contradiction and
  sent you hunting for a typo that was not there. It now reads `Option
  --add-sha256-checksum needs a value, as `--add-sha256-checksum=...`.` An
  option that really does not exist still says `Unknown option`. A test ties
  the list to what the parser matches, so it cannot drift as options are
  added.

- `--fix-typos` catches a repeated anchor: `||||cdn.example.com/path` becomes
  `||cdn.example.com/path`. `||` anchors a host name and `|` the start of a
  URL, so a third pipe anchors nothing and the rule matches no address --
  it blocks nothing, silently, and the line is otherwise unremarkable enough
  that a list run never mentioned it. Typed by hand, from one key too many on
  a rule meant to carry `||`.

  Only the anchor at the start of the pattern, after an `@@` where there is
  one. A `|` run inside the options is the author's business: a `domain=`
  separator or part of a `$replace=` expression is left alone, as is a
  pattern with no address in it. Not one line in easylist, uAssets or
  AdGuard's filters starts with three anchors, and the rule makes no claim
  across those 377 files.

- `validate-checksum` and `validate-checksum-and-fix` are settings now, in
  both forms the other checksum options have: a global list of files, or
  `= true` under a `[filename]` section. They were command-line only, so a
  repo could keep `add-checksum` in `.fopconfig` but had to pass its checking
  by hand every time.

  The named-list and per-file forms are decided in one place for every option
  that has both, rather than per pass. A pass gated on the named list alone
  never ran for a file whose section asked for it -- which is the bug
  `add-checksum` had.

- Fixed: `--check-file=` now validates and repairs the file it was given.
  `--validate-checksum-and-fix=` reported a checksum invalid and left it that
  way, because the repair pass lives in the directory walk that this mode
  never enters. Reporting did work, but only because the locations list falls
  back to the working directory and the walk found the same file again --
  which also printed every verdict twice. The named file is now validated
  once, directly, and the walk is skipped in this mode. Both routes share one
  implementation, so neither can drift from the other again.

- Fixed: `--validate-checksum-and-fix=` reported a checksum invalid, said it
  was fixing it, and wrote nothing, when the existing value merely ended with
  the correct digest -- `! Checksum: Xw7dGp...` where `w7dGp...` was right, as
  a stray character from a bad edit or a merge leaves behind. The guard
  against a needless rewrite asked whether the line ended with the computed
  checksum rather than comparing the value, so the two validate modes
  disagreed about the same file: one called it invalid, the other left it
  alone. A correct checksum is still not rewritten, in any spacing, so no
  list starts churning.

- `--add-sha256-checksum=` alone, on a list that carries an ABP checksum,
  now says that it left that checksum stale. Writing the header rewrites the
  file and the ABP checksum covers that line, so the checksum stops matching
  -- and the sort's own stale-checksum warning cannot see it, because that
  one fires when the *sort* rewrote the file and this pass runs after it. The
  list published with a checksum that no longer validated, silently: the same
  trap `--add-timestamp=` had. Asking for both in one run is unaffected, and
  a run that rewrites nothing stays quiet.

  Both flags remain independent: either alone, both together, globally or
  under a `[filename]` section.

- A second `! SHA256:` line is dropped rather than left behind, as the ABP
  checksum has always done with its duplicates, and the run reports how many
  it dropped. The writer replaced the first match and kept the rest, so a
  file could carry a stale digest indefinitely -- invisibly, because
  `verify_sha256` reads the first line and called the file valid with the
  stale one still in it. Writing a header the file already has still changes
  nothing, so nothing starts churning.

- The sort's stale-checksum warning covers the new header. A list carrying
  `! SHA256:` that is sorted without `--add-sha256-checksum` publishes a
  digest for the text before the sort, and nothing in the run said so --
  the same trap the warning has always covered for `! Checksum:`. Each
  condition tests its own header, so a list with only one of the two is not
  told about the other. `add-sha256-checksum = true` under a `[filename]`
  section suppresses it exactly as the flag does.

- `--validate-checksum=` and `--validate-checksum-and-fix=` cover the new
  header where a list carries one, and `and-fix` repairs it before the
  checksum so both end up consistent in a single pass. A list without the
  header is not failing anything, so it is passed over silently -- unlike a
  missing ABP checksum, which is the whole point of asking. Neither mode adds
  the header to a list that never had one; `--add-sha256-checksum` does that.
  The case this catches is the one the ABP checksum cannot: a header left
  stale while the MD5 was refreshed.

- The "Create PR at:" link covers more than GitHub and GitLab. Codeberg, Gitea
  and Forgejo take GitHub's compare shape, so they produce a working link now
  instead of "create PR/MR manually in your git web interface" --
  `--commit-mask-exempt-hosts` already names that family in its own help text,
  so FOP knew those users existed while handing them nothing here.
  
  `--pr-url-template=` and `pr-url-template` serve the rest, as
  `commit-url-template` already does for commit links: `{base}`,
  `{base_branch}`, `{pr_branch}` and `{body}`, with the body percent-encoded
  and an explicit template beating detection. Bitbucket is deliberately not
  built in -- its form takes parameters this has not verified, and a
  confidently wrong link is worse than none, so it is served by the template.
  
  The host decides, not the path: a repository called `github-mirror` on a
  private forge is not GitHub. GitHub and GitLab links are unchanged, body and
  all. An absent body takes its parameter with it, whatever the template calls
  it, where that used to be hardcoded to the two names the built-in templates
  use -- so a custom template kept a dangling `&text=`. A placeholder in the
  middle of a template is left as written rather than guessed at.

## [6.3.0] - 2026-11-30

- `--add-timestamp=` stamps the files it names and no others. It had become a
  single global flag -- true as soon as anything was named -- which the sort
  then applied to every file it wrote, so naming one list rewrote
  `! Last modified` in all of them. That is the same silent publish as the
  checksum bug by another route: a file handed a fresh timestamp, with no
  checksum pass of its own, goes out carrying a checksum for its previous text.
  Both options resolve through one `file_named` helper now, by file name or
  path suffix, as `--add-checksum=` already did; a `[filename]` section is
  unaffected, having always been scoped to its file.
- Tests run the built binary where the behaviour lives in `main.rs`'s own
  wiring. Which file a named option resolves to, and which passes open, sit
  inside `process_location` and its closures, out of reach of the unit tests --
  and mutations there survived a suite that covered every helper they call.
  Reverting either fix above now fails `tests/cli.rs`.

- A `[filename]` section asking for `add-checksum` is honoured on its own. It
  was parsed and then dropped: the pass that writes checksums only opened for a
  file named on the command line or in the global list, and the test for
  overrides sat inside that pass, where it never ran. The two options are
  written in different places -- the timestamp inside the sort, the checksum
  only afterwards -- so a file with both came out carrying a fresh
  `! Last modified` and a checksum for the text before it. That fails
  validation, in the published list, with nothing said: EasyListHebrew escaped
  it only because their workflow calls `--add-checksum=` again afterwards, a
  call that looked redundant and was not. The sort is told as well, so it stops
  advising that `add-checksum = true` be added to a file that already has it.

- The documented config example covers every setting FOP reads. Eight were
  missing -- `check-rules-on-add`, `remove-bad-rules`,
  `remove-non-domain-on-add`, `disable-ignored`, `ignore-all-but`,
  `localhost-files`, `limited-quiet` and `parse-adguard-files` -- seven of them
  documented as command-line flags only, so a reader had no way to know they
  belong in `.fopconfig` too, and the last not documented at all. A test now
  reads the `ini` block out of README.md and checks each key against the table,
  because a misspelling in the documentation is worse than an omission: it gets
  copied, does nothing, and says so only through a warning the reader has to
  notice.
  
  Nine more followed on a second look: `min-rule-length` and
  `ignore-line-minimum`, the three conversion options, `add-checksum` and
  `add-timestamp`, `git-binary` and `output-diff`. The first audit had searched
  the whole file for each name and found `min-rule-length` in the flag table,
  which answered "is it mentioned" rather than "is it where a reader would
  look", so the test checks both directions now: a documented setting FOP does
  not read, and a setting FOP reads that the example leaves out. The example
  covers all 61. `add-checksum` and `add-timestamp` say outright that they take
  file names globally and booleans only in a `[filename]` section, since a bare
  `add-checksum = true` names a file called "true" and does nothing.

- `--min-rule-length=N` and `min-rule-length` set how many characters a rule
  must have to be kept. The floor was hardcoded at 3 -- `##a`, `*/*` and `/a/`
  are all valid at that length -- and now it is a number, settable globally or
  under a `[filename]` section, with 0 meaning no floor, as
  `--ignore-line-minimum` already asked for. The default is unchanged, so
  nothing moves unless the number is.
  
  Raising it removes rules, each removal reported, and the cost climbs quickly:
  over easylist's 201,258 rules a floor of 5 drops `t.me`, 6 drops `at.ua` and
  `wp.pl` as well, 7 drops sixteen, and 8 drops 217 -- among them real ad-id
  patterns like `/72890-`. Bounded at 64 so a mistyped value cannot empty a
  list. A value that is not a whole number is ignored, as `threads` is.

- A misspelled `.fopconfig` setting is reported instead of ignored. Every key
  FOP reads is listed in one table, and anything else in the file -- at the top
  level or in a `[filename]` section -- is named once after the config is read:
  `Ignoring 4 unrecognised setting(s) in .fopconfig: [l.txt] no-sorts,
  ignoredir, no-combine-hastext, sort-by-domains`. Silence was the wrong answer
  for a hand-written file: `no-combine-hastext` leaves the has-text merge on
  and `sort-by-domains` leaves the order alone, while the reader believes
  otherwise. It warns and continues, so a config carrying a key for a newer FOP
  still runs, and a correct key beside a typo still applies. The table is kept
  level with the code by a test that extracts the keys from main.rs itself, and
  dropping an entry fails to compile on the array length before that test even
  runs. `;` counts as a comment now alongside `#` -- it never set anything, a
  `; note = x` line being read as a key called "; note" and dropped, but
  reporting unknown keys would have told anyone used to INI files that their
  comment was a bad setting.
- `--show-config` no longer blocks when nothing is watching. It ended with
  "Press Enter to continue...", which made it unusable from a script -- it hung
  until stdin closed, in a git repository or out of one, with `--no-commit` or
  without. The pause is now gated on an interactive stdin: 124 under `timeout`
  before, 0 now, and no prompt in piped output.

- Two lists sharing a stem no longer race on the file the sort writes through.
  It was `filename.with_extension("temp")`, so `a.txt` and `a.list` both became
  `a.temp` -- and with more than one extension in `file-extensions` the two are
  sorted in parallel, on that one path. Measured at 20k lines each: one of the
  pair was left unsorted in all six runs, and in one run content crossed
  between the two files. Appending instead gives `a.txt.temp`, unique per file,
  and keeps the `temp` extension the walker skips. The default is a single
  extension, so a list set like easylist was never exposed.

- The unsettled-sort warning tells a two-result cycle from a sort still on the
  move. It claimed "another run will change it again", which is wrong for the
  shape that actually occurs: Eyeo's exception snapshot alternates between two
  orders, so four passes land back on the same one and five consecutive runs
  wrote identical bytes. It now says the order is arbitrary rather than
  unsettled, and names `sort-by-domain = true`, which stops it.
  
  The cause, found by dumping each pass: the pre-merge sort keys on the line
  with its domain list stripped, so every rule sharing a selector ties, and a
  stable sort leaves them in arrival order. `combine_filters` merges adjacent
  lines only, so which rules merge depends on that order -- and without
  `sort-by-domain` no later sort imposes a total order, so the dependence
  carries into the next pass. Two `#@#` rules with domain lists of 584KB and
  52KB drift eight and ten lines each pass, byte-identical, which is what
  proves the order is not a function of the content. The sort itself is
  unchanged: fixing that means tie-breaking the pre-merge sort on the whole
  line, which would re-order every tie group in every list FOP touches.

- The cosmetic typo fixes skip a slash-delimited regex rule. Inside one, `#`,
  `,` and `..` are regex syntax: uAssets carries a `$doc` rule whose pattern
  ends `\/#[A-Z][a-z]{5,}@[a-z]+\.com$/`, and the single-`#` fix read the
  `#[A-Z]` as a cosmetic rule missing its second `#` and rewrote it to `##`,
  corrupting a live rule. `fix_double_separator` already carried that guard;
  it is now one `is_regex_rule` both use, and a regex rule's options are still
  checked -- only its pattern is off limits.
- The wrong-domain-separator fix only looks at the options. The `|` it keys on
  was meant to continue a `domain=` list, but `||` opens a network rule's host
  anchor too, so a comma anywhere in a pattern was rewritten: AdGuard's own
  list carries `@@||cloudssh.us,kissmanga.in^$generichide`, which matches
  nothing because a hostname cannot hold a comma, and the "repair" to
  `|kissmanga.in` was just as dead. A comma in a query string went the same
  way.
- Both were found by running the scan over current sources rather than
  reasoning about it: 189 AdGuard filter files and 35 uAssets files (387k
  lines, 17.6k scriptlet rules) now draw one claim between them, and it is a
  real typo -- `odstranitvirus.cz,,utanvirus.se` in uAssets' badware.txt.

- The double-comma fix no longer rewrites scriptlet arguments. It ran over the
  whole rule although its own note said "in domain list", so a comma run after
  the cosmetic separator -- where a comma is data, not a separator -- was
  collapsed: `##+js(aeld,, adb)` became `##+js(aeld, adb)`, which moves `adb`
  from the handler pattern to the event type. uBO compiles the type anchored,
  so only an event literally named `adb` would match and the rule goes quiet.
  All seven such rules in this repo's own fixtures were being rewritten, among
  them a positional gap in `trusted-click-element` and comma runs inside
  `trusted-set-cookie` values. Escaped commas are left alone too: `\,` is a
  literal inside a value, so a run containing one was never a doubled
  separator. A genuine `domain,,domain` list is still repaired, in every
  cosmetic variant.

- The typo scan says nothing when it finds nothing. With `fix-typos = true` in
  `.fopconfig` the scan runs on every publish and the lists are clean nearly
  every time, so "No typos found" was a line per run -- around 250 a day in
  easylist -- announcing that nothing had happened. The count is still printed
  when something was fixed, with the per-line before and after.

- The retry sequence as a whole now stops after half the time a FOP waiting for
  the repository lock will sit through. Bounding each limit alone was not
  enough: the fetch retry nests inside each push cycle, so the two multiply
  rather than add, and `push-retries = 20` with `fetch-retries = 10` was a
  legal pair that would spend half an hour sleeping while holding the lock --
  three times what any waiter gives it before exiting. Derived from the lock's
  own ceiling in code rather than written as a number, so the two cannot drift
  apart. The defaults are nowhere near it, and a run that stops this way leaves
  the commit in place and prints what to run, as the other retry exits do.

- `push-retries` and `fetch-retries` in `.fopconfig` set what FOP had fixed at
  5 and 3. What is worth waiting for depends on the remote: a race is common
  against a busy shared repository and an outage brief against GitHub, while a
  self-hosted remote on a poor link may want the fetch tried more often and a
  quiet clone with one publisher needs neither. Bounded at 1-20 and 1-10,
  because both are spent while the repository lock is held and a run that keeps
  retrying keeps every other FOP queued behind it; one is the floor, since zero
  would mean not pushing or not fetching at all, which `--no-commit` and
  `--no-rebase-on-fail` already say. A malformed line is ignored rather than
  fatal, as `threads` is. Both need `rebase-on-fail` left on, which gates the
  retry path entirely.

- A push that failed because the remote could not be reached is tried again:
  the fetch that follows it gets up to three attempts, 2s then 4s apart. Only
  the five push retries existed before, and those are spent only on a rejected
  push -- a race -- so an outage got one attempt and the run stopped. It is
  safe to repeat because `fetch_and_rebase` returns the fetch's own failure
  before the rebase begins, leaving the working tree untouched between tries.
  Judged on the cause git prints, not on "Could not read from remote
  repository", which git prints for a misspelt remote as well: a refused key,
  a repository that is not there and a conflict are answers rather than
  outages, and asking again would hold the lock for nothing. Measured: a DNS
  failure retries twice and gives up, a bad remote path does not retry at all.
  Both transports are covered: https is worded by curl rather than ssh --
  "Could not resolve host:" where ssh says "hostname" -- so a remote on Gitea,
  GitLab or anything self-hosted had no retry until each was measured, and
  curl's own RPC failures and 5xx replies are counted too. The rejection that
  drives the push retries needs nothing added: those messages come from git
  itself, and a race against a plain bare repository over the filesystem is
  recognised the same as one against GitHub.
  Worth knowing that the wait is the three attempts as well as the 6s between
  them -- a resolver that hangs rather than failing took 47s in total -- and
  the lock is held throughout, so a longer outage is still left to the next
  run, which publishes the backlog.

- `--check-file` and the `--fix-typos` scan take the repository lock, which
  only the directory sort did. Both write lists: `--check-file` sorts, writes,
  adds checksums and commits, and the typo scan rewrites a whole file from
  content it read earlier -- the one shape that can revert another FOP's
  commit rather than merely race it. A manual run can now wait on a publish,
  and stops after the ten minutes rather than writing unserialised; the
  publish scripts are unaffected, since they hold the lock themselves and pass
  `--no-repo-lock`. One phase at a time and each guard dropped before the next
  phase asks, because `flock` is not reentrant and a run doing both would
  otherwise wait its ten minutes out on itself.

- `^^` in a network rule's pattern is reported as a typo, and fixed under
  `--fix-typos`, beside the `$$`, `,,` and `..` it already knew. `^` stands
  for one separator character or the end of the address, so a second asks for
  one more than the author meant: `||id5-tech.io^^` does not match
  `https://id5-tech.io/ads.js`, which `^` alone does. It is legal syntax
  rather than a parse error, so nothing rejected it and the rule quietly
  blocked less than it read as blocking. Only the pattern is looked at: an
  option carries regexes of its own -- `$replace=`, `$header=` -- and in a
  slash-delimited pattern `^` is an anchor, so both are left as written. What
  is looked at also has to be a URL pattern: one holds no whitespace, and it
  carries a `.` or a `/`, without which the line holds no address to speak of.
  `^` is not legal in a host name, so no valid hosts entry carries `^^`; but
  FOP's hosts check validates only the address and keeps whatever follows as
  the host, so a malformed `0.0.0.0 weird^^host.example` is read as an entry
  and left as written everywhere else -- the typo pass should not be the one
  path that rewrites it.

- A PR description cut at its 1700-byte limit is cut on a character boundary.
  `String::truncate` takes a byte index and panics unless that index is one,
  and a rule's domains or selector may be in Cyrillic, Hebrew or CJK -- the
  lists carry plenty -- so the cut could land inside a character and bring the
  run down. The panic came while the change record was locked, which left the
  lock poisoned for everything that read it afterwards.

- The merge listing in a `--pr-show-changes` description is one entry per
  merge, naming the rules that went in and the line that came out. Merging
  runs pairwise, and the listing followed it step by step: a group of five
  rules read as four entries, three of them naming a line the next step had
  already consumed and which never reached the file, each repeating a domain
  list that grew as it went. Two such groups filled the 1700 characters a
  description is allowed and left no room for the typos, the dropped
  subdomains or the duplicates. A merge that a later pass extends is folded
  into the entry it extends, for the same reason. An entry names the first few
  of its rules and counts the rest: a merge draws in every rule that shares a
  selector, easylist has groups of fifty, and one of those printed whole is
  1679 of the 1700 characters a description is allowed -- it would fill the
  body by itself and cut off every merge after it. The count stays a count of
  rules merged away, and what is left to report is now that count less the
  rules the listed entries account for, rather than the number of entries
  printed -- which mixed a count of groups into a count of rules.

- The sort runs again on what it wrote, until the file stops changing. A
  section is ordered by selector or by pattern according to which kind of rule
  it holds more of, counted as the section is read -- and merging network
  rules collapses many lines into one, so that count could tip the other way
  and the next run would order the section differently, bringing rules that
  share a selector together and merging them at last. One run therefore left a
  mixed section both under-merged and about to move: uAssets took three runs
  to settle and AdGuard's filters two, each with a diff of its own, and the
  last of those merged 171 AdGuard rules the first run had left apart. A file
  already in FOP's order is unchanged by the first pass, which is the fixed
  point proved, so the lists FOP keeps pay nothing -- 0.05s for the easylist
  tree either way, and its 163 files come out byte for byte as before. A file
  that really is rewritten pays once for the runs it used to take by hand:
  AdGuard's four files, 683k lines, 0.24s against 0.49s. `--benchmark` times
  one pass, as it did.

- `--check-file` with no file given checks the whole location, as a bare run
  does, instead of stopping at "Unknown option". It says so when it does, so a
  run cannot widen without a word, and `--check-file=` with an empty value is
  still refused: that form is a script expanding an unset variable, not a
  choice. Written with a space -- `--check-file list.txt` -- the file would be
  read as a location and reported as not a folder, so the notice names it and
  gives the `--check-file=list.txt` form to use instead.

- A filter list written with classic-Mac line endings (a bare `\r`) is read as
  the lines it actually has. `lines()` splits on `\n` alone, so such a file
  arrived as one enormous line: not a rule in it could be sorted, every `\r`
  survived the rewrite, hosts detection counted no entries, the stale-checksum
  notice could not find the checksum line, and the run reported `Sorted:`
  regardless. Those endings are now rewritten to `\n` before anything reads a
  line, and are reported separately from the CRLF notice, whose advice --
  `core.autocrlf`, `.gitattributes` -- does nothing about a bare `\r`. Only a
  file with no `\n` in it at all counts as one, which is what `file` and
  dos2unix mean by CR line terminators: where a file has `\n` endings, a stray
  `\r` cannot be told from one, and splitting the line there would leave the
  tail to be tidied into a rule of its own or dropped as debris, so
  `example.com##.zzz` written with a `\r` in it would quietly become
  `example.com##.zz`. Such a byte stays where the author put it. Windows
  `\r\n` was converted before and still is: one vectorized pass over the bytes
  (`memchr`, already in the dependency graph, so nothing more is built) now
  classifies both kinds in place of the byte-at-a-time CRLF scan, measured at
  some thirty times that scan's speed, so the fix adds no work to the sort.

- The ABP checksum is computed from slices rather than one byte at a time. The
  normalization it needs -- drop every `\r`, collapse a run of `\n` to one --
  was done with a `consume` call per byte, which held md5 to 367 MB/s against
  the 693 MB/s it manages on slices; everything between one ending and the
  next now goes in as one slice, found with `memchr2`. Over the 163 files of
  the easylist tree the output is byte for byte what it was, and a checksum
  written by 6.2.3 and one written by this build agree.

## [6.2.3] - 2026-11-18

- A publish commits the filter lists it sorted, not whatever else the working
  tree was holding. The commit was `git commit -a`, which stages everything:
  16.6 MB of `fop-linux`, `fop-mac` and `fop-win.exe` reached the easylist
  repository inside automated "M: Update" commits, a binary having been copied
  into the clone while a publish script was running. The scope is the same
  filter the sorter collects files with, so the two cannot drift, and anything
  left modified is named on stderr rather than silently skipped. The PR path is
  scoped the same way. `--commit-all` (config `commit-all`) restores the old
  sweep exactly.

- One FOP at a time per repository. The lists are sorted by a loop of scripts
  over a single clone, two of them often at once, and nothing serialised that:
  12 concurrent pairs produced 12 commits instead of 24, ten `index.lock`
  collisions, nine `cannot rebase: You have unstaged changes`, three
  repositories wedged on a stale `.git/rebase-merge`, and one appended domain
  lost outright, swallowed by the autostash in the other run's sync. FOP now
  holds `fop.lock` inside the git directory across the span that reads,
  rewrites, commits and pushes, waiting up to ten minutes and stopping rather
  than proceeding unserialised -- the rule stays in the working tree and the
  next run commits it. `--no-repo-lock` (config `no-repo-lock`) skips it, which
  a script that holds the same lock file must pass, since `flock` is not
  reentrant.

- An unfinished rebase is noticed before the lists are rewritten rather than
  after a pull has failed, since an interrupted rebase can leave conflict
  markers that sorting then writes into the lists in sorted order.

- One fetch per publish instead of two. A fetch costs about 2.7s against the
  easylist remote where a whole sort is 0.04s, and the lists publish around 270
  times a day, so the repeat spent roughly 12 minutes a day inside the publish
  lock.

- A commit git refused is reported instead of being announced as a success.
  `commit -a` had the whole tree to commit and so all but never failed, which
  is why its exit status was dropped; with a pathspec it exits non-zero when
  nothing in the scope has changed, and FOP printed "Commit successful" with the
  previous commit's URL and exited 0. It now says what happened and exits 1.

- `fop --check-file=list.txt` committed nothing at all. `Path::parent` answers
  `Some("")` for a bare filename rather than `None`, so the empty path reached
  `--work-tree=`, where git reports an empty diff: the run said "No changes have
  been recorded by the repository" and stopped, while `--check-file=./list.txt`
  committed normally.

- A uBO scriptlet argument that holds its own parentheses is left as written.
  The spacing step splits arguments on every unescaped comma and rejoins them
  with `", "`, which is the point of it for `set, foo, true` and a rewrite of
  the author's text for `,G=null),clearTimeout(K),!`. A `(` or `)` in the
  arguments now means the rule passes through untouched; its domains are still
  sorted, and quoted arguments are left alone as before.

- Dependencies updated, `similar` 2.7.0 to 3.2.1 among them. It renders the
  unified diff FOP prints and writes with `--output-diff`, and produces the
  same diff byte for byte.

## [6.2.2] - 2026-11-02

- Fixed the options table in the README, which had been broken since the
  checksum notice went in. The note was written directly beneath the
  `--no-combine-has-text` row with a blank line before it, and a markdown
  table ends at the first blank line -- so the table stopped eight rows in
  and the remaining 65, everything from `--no-msg-check` to `--version`,
  rendered as plain text with literal pipes on the repository page. The note
  now sits below the last row. The other eight markdown files were checked
  for the same mistake and are intact.


- `--sort-by-domain`, which orders cosmetic rules by domain and then by
  selector within a domain, instead of by selector alone. Also
  `sort-by-domain` in `.fopconfig`, for a run or under a `[filename]`
  section. Off by default, so no existing output moves.

  Asked for by @EasyListHebrew, whose list is maintained a site at a time:
  ordering by selector scatters one site's rules down a section, and what
  they want is to read them together.

  ```text
  default            apple.co.il###banner
                     apple.co.il,mango.co.il,zebra.co.il##.ad
                     apple.co.il##.other
                     mango.co.il##.promo

  --sort-by-domain   apple.co.il###banner
                     apple.co.il##.other
                     apple.co.il,mango.co.il,zebra.co.il##.ad
                     mango.co.il##.promo
  ```

  Ordered last, over the finished lines, which is what makes it free of
  consequence: the sort still orders by selector first, because that is what
  puts identical selectors next to each other for the merge, and this
  reorders afterwards. So every merge survives -- 55,924 cosmetic lines in
  uAssets and 115,037 in AdGuard's filters, the same counts either way.
  Ordering by domain *before* the merge would have cost them, which is what
  the mutant that moves it earlier is there to catch.

  Two limitations to state plainly. A merged rule can only sit in one place,
  so `a.com,b.com,c.com##.ad` files under `a.com` and is not next to b.com's
  or c.com's own rules; single-domain rules, which are most of them, group as
  expected. And it orders the whole section, not only its cosmetic rules: a
  mostly-cosmetic section still holds network rules, and those move too --
  from case-sensitive to case-insensitive order, `||apple.com^` ahead of
  `||Mango.com^`, which is how a mostly-network section is already ordered.
  920 such lines in uAssets and 1,520 in AdGuard's filters. A list's order
  does not affect what it blocks, so this is presentation, but it is more
  than the flag's name suggests.

  Where the odd ones land, since both fall out of the bytes rather than being
  chosen: a rule with no domain sorts first (`#` is 0x23) and one with only
  `~` exclusions sorts last (`~` is 0x7e), with the letters in between, so
  the two kinds of "everywhere except" rule end up at opposite ends. 400 of
  the latter in AdGuard's filters, none in easylist.

  Incompatible with `--no-sort`, which wins: that flag already suppresses
  every other reordering, and a run told not to sort should not come back
  sorted. Reported the way FOP reports its other clashes, a warning naming
  which one is in use, and resolved on the arguments rather than at the
  command line so that a `.fopconfig` setting both is caught by the same
  rule. Six other pairs compose correctly, including with
  `--no-combine-has-text`, `--no-drop-covered-domains` and `--alt-sort`.

  It also settles an inconsistency worth knowing about. FOP chooses the order
  per section from whether cosmetic rules outnumber network ones, and the two
  branches order differently -- so a list already gets selector order in its
  cosmetic sections and domain order in its network-heavy ones, with the
  boundary at parity:

  ```text
  4 cosmetic + 3 network   merged, ordered by selector
  4 cosmetic + 4 network   not merged, ordered by domain
  ```

  With the flag set, one list reads the same throughout.

  On EasyList Hebrew's own list it moves 1,346 lines.

  The sort itself is a cached key, stable, and both halves of that were got
  wrong first time and fixed by measuring. The reasoning had been that a key
  costs a lowercased copy of every line where a comparator costs nothing, so
  `sort_unstable_by` with `cmp_ascii_case_insensitive` must be cheapest. It
  is the slowest of the four:

  ```text
  sort_unstable_by + comparator    1.03 ms
  sort_by + comparator             0.83 ms
  sort_by_cached_key(domain)       0.26 ms
  sort_by_cached_key(whole line)   0.25 ms
  ```

  The comparator folds case on every byte of every comparison, and two merged
  lines share thousands of bytes of domain list before they differ; a key
  folds once a line and then compares with memcmp. 4.2x, for one word.

  Stability was the worse mistake. Comparing without regard to case makes
  lines equal that are not identical -- a deduplicated section still holds
  `###ad-top` beside `###Ad-Top`, because a CSS id is case-sensitive in HTML
  and both rules are wanted, and easylist's general hide list has 440 such
  keys across 973 lines. An unstable sort leaves those in whatever order
  falls out, discarding the selector order they arrived in. So the first
  version silently scrambled 973 lines' ordering while being four times
  slower, and the comment explaining why equal keys "cannot arise" was the
  part that was wrong. Five mutants, all caught.

## [6.2.1] - 2026-11-01

- Say so when a sort leaves a checksum behind. A list is rewritten around its
  own `! Checksum:` line, which then describes contents that no longer exist;
  ABP and uBO check it on download, so the list can be turned away by the
  clients it is for. Nothing said so before -- the sort reported `Sorted:` and
  exited 0:

  ```text
  Checksum not updated: EasyListHebrew.txt was rewritten and its `! Checksum:`
  line left as written, so the checksum no longer matches. Add
  `add-checksum = true` under `[EasyListHebrew.txt]` in .fopconfig, or pass
  `--add-checksum=EasyListHebrew.txt`.
  ```

  Advisory, like the note about a network rule with no dot in its domain.
  Nothing fails, no exit code changes, and `--quiet` and `--limited-quiet`
  silence it.

  Raised where the file is written, which is the only place that knows both
  halves: that the file really did change, and that no checksum is coming for
  it. A first attempt put it under the title header instead, and that version
  warned every run about lists already in FOP's order, since before any file
  is read it can only ask whether a checksum will be updated, not whether one
  was invalidated. It also had to walk the tree and read every file's header
  to ask. Written where the rename happens, both contents are already in hand
  and the change has already been tested, so it costs no read at all.

  Found while checking FOP against EasyList Hebrew, whose published list
  validates clean and fails validation after a plain sort. Their own workflow
  validates and then re-adds, so they were never exposed; a maintainer sorting
  by hand before committing is.

  `SortConfig` gained `add_checksum`, resolved per file where the other
  per-file options are, since `add-checksum` is a list of names on the command
  line and a boolean under a `[filename]` section. Five mutants, four caught;
  the fifth is the per-file override reaching the sort through
  `process_location`, which no unit test enters -- removing it makes a
  `[list.txt] add-checksum = true` list warn, which a live run catches.

- Docs for the two `:has-text()` changes, and two lines that had become
  wrong. `parsing.md` told the reader that `##^script:has-text(...)` is an
  "HTML filter; `:has-text()` merging applies" and that merging "also covers
  uBO HTML filters (`##^`)" -- the opposite of what FOP now does. The
  exceptions row explained why two exceptions are never merged and stopped
  there; it now also says what merging the hiding rules does from the other
  side, which is the failure that prompted the change.

  `--no-combine-has-text` is in the options table, the `.fopconfig` sample and
  the per-file list, and the `[$...]` rows now say such a rule is never
  merged, which is true since the fix earlier in this release.

  Also `--no-commit-mask-bare`, which turned out to exist in the argument
  parser and nowhere else: not in the README, not in `parsing.md`, not in
  `--help`. Found by diffing what the parser accepts against what the docs
  list. That audit now comes out clean on per-file options -- 16 accepted, 16
  documented, none fictional.

- `--no-combine-has-text`, which keeps sibling `:has-text()` rules as separate
  rules. Also `no-combine-has-text` in `.fopconfig`, for a run or under a
  `[filename]` section.

  Folding rewrites a selector, and an exception cancels a rule only by
  matching its selector text, so an exception FOP cannot see stops applying:
  one in another subscription, or in a user's own filters, or simply in
  another file, since the sort runs a file at a time. The commit before this
  one stops HTML filters folding outright, because there a rule that quietly
  stops being excepted strips a script from a working page. This covers the
  rest, where the consequence is a visible ad rather than a broken site, and
  leaves the judgement with whoever knows what excepts their rules.

  Per file is the shape it is wanted in. A repository that ships an ABP list
  and a uBO list can keep folding on the first and turn it off on the second,
  where `:has-text()` actually lives:

  ```ini
  [EasyListHebrew-uBO.txt]
  no-ubo-convert = true
  no-combine-has-text = true
  ```

  Default unchanged: folding stays on, so no existing output moves.

  Five mutants, four caught. The survivor is `file_config`'s copy-through
  inside `process_location`, which no unit test reaches -- the same gap
  `--no-drop-covered-domains` hit. Forcing it on makes a global `.fopconfig`
  key be ignored when sorting a directory, which a live run catches and the
  suite does not; `process_location` wanting test coverage is its own job.

- Stop folding `##^...:has-text()` HTML filters together. Reported by
  @EasyListHebrew, who moved a list onto FOP and found a webmail had stopped
  working.

  uBO cancels a filter with an exception only when the selector matches text
  for text. Its HTML filtering engine stores an exception as `-${compiled}`
  and asks `all.has(`-${selector}`)`, a set lookup on the compiled selector,
  so folding three hiding rules into one regex left no rule carrying what the
  exceptions named:

  ```text
  mail.walla.co.il#@#^script:has-text((window)}catch)
  mail.walla.co.il#@#^script:has-text(responseText)
  sheee.co.il,walla.co.il##^script:has-text((window)}catch)
  sheee.co.il,walla.co.il##^script:has-text(200===)
  sheee.co.il,walla.co.il##^script:has-text(responseText)
    -> sheee.co.il,walla.co.il##^script:has-text(/\(window\)\}catch|200===|responseText/)
  ```

  Both exceptions stopped cancelling anything, the merged rule stayed active
  on the mail subdomain, and scripts holding `responseText` were stripped out
  of a working webmail. The escaping was right; the identity was not.

  The intent cannot be expressed in merged form at all, which is what settles
  it: an exception written to match the merged selector would except every
  pattern inside it, including the `200===` that list deliberately keeps
  blocking on that subdomain. No rewrite on the list's side recovers it.

  `##^` filters the response stream, so a rule that quietly stops being
  excepted removes a script from the page rather than leaving an ad visible --
  the reason to hold these back rather than try to be clever. It needs no view
  of the exceptions, so it holds however the list is laid out, including when
  the exception lives in a file of its own as uBO's `unbreak.txt` does.

  Every `^` selector, not just `^script`. Counting what carries
  `:has-text()` across uAssets, AdGuard's filters, EasyList and liste_fr:
  326 `^script`, 32 `^script[data-cfasync]`, 4 `^style`, 2
  `^template:content(script)`, and a dozen `^html > ... > script` chains
  built from `:not()`, `:has()` and `:upward()`. Matching on `^script` would
  have left `^style:has-text()`, which strips a stylesheet, and those chains.
  `:has-text()` is the only foldable pseudo that appears on a `^` rule at
  all -- no `:abp-contains`, no `:min-text-length`.

  Ordinary DOM rules still fold: `example.com##h1:has-text(adblock)` and
  `…(supporter)` still become `…:has-text(/adblock|supporter/)`. The cost
  falls on uAssets alone, which has 340 `^` rules ending in a foldable
  pseudo; AdGuard's filters have none, using `$$` for HTML filtering rather
  than `##^`, and EasyList has none either.

  FOP's own comment had reasoned halfway to this and stopped: it already
  declined to fold exception rules, on the grounds that doing so would leave
  the rules they cancel un-excepted, but then recorded that "a hiding rule
  stands alone, so nothing has to match its text". A hiding rule does not
  stand alone. Exceptions name it.

- `npm install` now fetches the MSVC+PGO build on Windows x86_64 instead of
  the mingw one. It is 10% faster and 295KB smaller, and the two produce
  identical output.

  Measured on a Windows runner rather than argued from inspection, which is
  what the MSVC binary was shipped alongside the mingw one to allow. Seven
  interleaved rounds, each sorting `test-lists/` (370k lines), milliseconds:

  ```text
  mingw, no profile (what this used to fetch)   best 1986   median 2123
  mingw + a profile collected on Linux          best 2044   median 2091
  MSVC, no profile                              best 1899   median 2006
  MSVC + PGO (what it fetches now)              best 1762   median 1911
  ```

  All four ran, and all three alternatives matched the mingw baseline file
  hash for file hash over the same input. Roughly half the gain is the
  toolchain and half the profile. The binary is also the smallest of the four
  at 2,561,024 bytes against 2,855,936, so the download shrinks too, and
  `+crt-static` means it still needs no `VCRUNTIME140.dll`.

  The third row is a route that had not been tried before and turns out not
  to be worth taking. rustup ships no profiler runtime for
  `x86_64-pc-windows-gnu`, which is why two attempts in September failed with
  E0463 and why the mingw build carries no PGO -- but that is
  `-Cprofile-generate`. `-Cprofile-use` needs no runtime, so mingw can consume
  a profile collected on another host, and it builds clean and runs correctly.
  It just measures out at 1.5%, with a worse best case, so the published mingw
  builds stay as they are.

  The mingw `windows-x86_64.exe` and `-v3` binaries are still published and
  still work, for anyone who wants them or hits trouble with the MSVC one.

- Run the test suite in CI on Linux, Windows and macOS, and gate the one test
  that cannot pass on Windows. Nothing had run the suite in CI at all: the
  three build jobs compiled the binaries and trained PGO by sorting
  `test-lists`, so a release could ship a failing test and anything
  platform-specific was exercised on Linux alone. `cargo test --release` now
  runs as the fourth step of each build job, before the version is bumped, so
  a failure costs no version number.

  The first Windows run it ever had came back 214 of 215 passing, and the one
  failure was the test's own doing rather than FOP's:
  `test_the_sync_before_a_push_does_not_go_through_git_pull` hands the program
  a `#!/bin/sh` wrapper made executable with `chmod`, and Windows honours
  neither a shebang nor the mode bit, so `pull_and_push` cannot run it and
  comes back having pushed nothing. It is now `#[cfg(unix)]`, like the three
  tests that already were. The shape it watches for is the same on every
  platform; a Windows version of it would want a `.cmd` wrapper of its own.

  Which is the point of running them: a test that has never run off one
  machine is not a test that passes, and this one had been accumulating that
  way since it was written. macOS is now the first machine other than this one
  to run the suite at all, and it passes there.

- Refuse a merge whose domain list is not a domain list. The guard above
  teaches the merge about AdGuard's `[$...]` prefix; this one needs to know no
  syntax at all. `FILTER_DOMAIN_PATTERN` captures `[^,]+` after `domain=`, so
  wherever a `$domain=` turns up with a rule after it rather than a list of
  domains the capture runs to the end of the line -- and a list of domains
  never holds a cosmetic separator, so a capture that holds one is the pattern
  having taken hold of the wrong thing, whatever put it there.

  It catches the `[$...]` corruption on its own: with the prefix guard removed
  entirely, all 776 of AdGuard's prefixed rules still survive. Which is the
  point of having it -- the prefix guard fixes the syntax that is known to bite
  today, and this stops the next one silently doing the same.

  It also shows the exposure was wider than the damage. Across AdGuard's
  filters 465 captures hold a separator where only 101 lines were actually
  lost, because corruption needed an adjacent rule to merge with; the other
  364 were one neighbour away from it. Of the 7,407 ordinary `domain=` lines
  in uAssets, easylist and listefr, not one capture holds a separator, so the
  refusal cannot block a real merge in any of them -- and their output is
  byte-identical either way.

  A cosmetic separator rather than a bare `#`, which the agreement fuzz showed
  to be too wide: its corpus carries `a.com#,x,~b.com##.ad`, a malformed
  domain list with a lone `#` that both merge paths should go on treating
  alike, and a bare-`#` test broke their agreement. Five mutants, all caught,
  and the one that needed a second attempt was the scan's own advance past a
  lone `#` -- the first case written for it put a comma in the capture, which
  `[^,]+` stops at, so the lines differed outside the capture and combine_pair
  refused them for its own reasons. It would have passed whatever the backstop
  did.

- Stop the merge destroying AdGuard rules that carry a modifier prefix.
  AdGuard writes a rule's modifiers in front of it, as
  `[$domain=/mirror\d+\.com$/]example.com##.ad`, and that `$` is not a network
  rule's option separator. `FILTER_DOMAIN_PATTERN` matched it anyway, and
  because its capture is `[^,]+` it ran straight past the `]` and swallowed
  the selector, so the merge read whole rules as one rule's domain list and
  joined them with `|`:

  ```text
  [$domain=/tulipbettv\d+\.com$/]##.footer-links
  [$domain=/tulipbettv\d+\.com$/]##.odds-container
    -> [$domain=/tulipbettv\d+\.com$/]##.footer-links|/tulipbettv\d+\.com$/]##.odds-container
  ```

  One unparseable line where there were two good rules. On AdGuard's own
  filters as they stand today that cost 101 lines: 58 corrupt lines holding
  what had been 159 rules, across 9 files. `tidy_rule` already passed a
  `[$...]` line through untouched, so the policy existed and the merge simply
  did not follow it; `rule_domains` now holds the merge and the prune to it as
  well, and such a rule is only ever sorted.

  Not a regression from the covered-subdomain prune -- 6.1.1 does the same
  thing, and `--no-drop-covered-domains` makes no difference. It needs a list
  that uses the syntax: easylist, uAssets and listefr have no such rule
  between them, and their output is byte-identical either way.

  The 101 lines come back, every one of the 217 lines that differ is a
  `[$...]` rule, and nothing else moves in 275,195 lines. Mutation testing
  put the catch at `combine_pair`: guarding that site alone already leaves the
  corpus correct, so the guards at `DomainRun::parse` and the prune are the
  same policy applied uniformly rather than behaviour a test pins, and are
  there so a later change to either path cannot bring the corruption back.

- Stop `--validate-checksum` following a symlink out of the tree. The stages
  that add and fix checksums test a directory entry with `entry_is_file`,
  which follows a link only while it stays inside the tree; this one used
  `Path::is_file`, which follows one anywhere. A repository FOP sorts can
  plant a symlink, so a list named to the flag could be `easylist.txt ->
  ~/.ssh/id_rsa`: FOP read the target, hashed it, and printed the verdict,
  which says whether that file exists and -- if it happened to carry a
  `! Checksum:` line -- what its contents hash to. Read-only, and the flag is
  command-line only so a repository cannot switch it on, but it is the one
  checksum stage out of four that was not guarded. Present since the flag was
  written.

  Hard links are not covered, deliberately: git records one as an ordinary
  file (mode 100644, the content, not a link), so a clone recreates a copy and
  the repository-supplied case cannot deliver one; a hard link needs local
  access to the filesystem already. The sort leaves a hard link's target alone
  in any case, writing through a temp file and a rename rather than into the
  shared inode.

  Three mutants, all caught, and the mutation run earned its keep twice: the
  first version of the test gave the out-of-tree file a valid checksum, so
  following the link reported "OK" and the test could not tell the old
  behaviour from the new one -- it now carries no checksum, so following it
  fails and passing it over reports nothing. The third mutant exposed a real
  gap: with the root left uncanonicalised, a tree reached through a symlinked
  directory would read every in-tree link as pointing out of the tree and
  quietly stop validating it, so there is a case for that too.

- Train the macOS PGO build with the allocator it ships with, the upstream bug
  having been fixed. 6.1.0 put `--no-default-features` on that one build
  because a `-Cprofile-generate` binary segfaulted on Darwin under rustc
  1.99.0, and dropping mimalloc stopped it; the note left behind blamed the
  compiler and the allocator together. That was the right observation and the
  wrong cause. `cc` was forwarding `-Cprofile-generate` to the C compiler as
  `-fprofile-generate`, and on Darwin that compiler is Apple clang, which
  writes raw profile version 10 where 1.99's LLVM 23 runtime expects version
  11: the `Values` field of `__llvm_profile_data` moved from offset 0x28 to
  0x30, so instrumented C read a pointer from the wrong offset and faulted
  (rust-lang/rust#163640, which is still open as a rustc issue, and
  rust-lang/cc-rs#1986). mimalloc is the only C this crate builds, which is
  exactly why removing it looked like the fix.

  `cc` 1.8.0 stopped forwarding the flag and the lock file has held 1.10.0
  since 6.1.1, so 6.1.1 and 6.2.0 both shipped with the workaround already
  redundant. Checked on a macOS 26 arm64 runner under rustc 1.99.1 rather than
  assumed: the training build with mimalloc compiles, runs a real sort of
  `test-lists` to exit 0 where it used to exit 139, writes 11 profraw files
  and merges them, and the aarch64 binary built from that profile runs. The
  same run did it without mimalloc as a control, which also passed, so the
  comparison means something.

  With the flag goes the machinery that served it: mimalloc is no longer an
  optional dependency, there is no `[features]` table, and the
  `#[global_allocator]` is unconditional again as it was before 6.1.0. The
  binary is the same size to the byte and sorts AdguardFilters, uAssets and
  easylist to identical output; most of its bytes move, the crate's feature
  set being part of what names its symbols. Clippy is clean and 215 tests
  pass.

- Take the two compatible updates on offer and hold `similar` at 2 again.
  `cargo update` moves `smallvec` 1.16.3 to 1.16.4 and `unicode-width` 0.2.2
  to 0.2.3, both transitive, the lock file staying at 57 packages with the
  same crates behind it and the binary losing 64 bytes (3,013,456 ->
  3,013,392). Every other direct dependency is already at its newest release:
  regex 1.13.1, walkdir 2.5.0, rustyline 19.0.0, rayon 1.12.0, ahash 0.8.12,
  base64 0.23.1, md5 0.8.1, owo-colors 4.4.0, urlencoding 2.1.3 and mimalloc
  0.1.52.

  `similar` 3.2.1 is the one thing held back, and the cost was measured again
  rather than carried over from 6.1.1's note: it compiles unchanged, but the
  binary `install.js` downloads grows 523,456 bytes, 17.4%, and the lock file
  goes from 57 packages to 61 -- `bstr`, `serde_core`, `serde_derive` and
  `syn`, so a proc-macro and serde in the tree of a diff crate. That is worse
  than the 405,760 bytes and 13.5% the previous 3.x cost, for no behaviour
  anyone has asked for, so 2.7.0 stays.

  Output is byte-identical across AdguardFilters, uAssets, easylist and
  listefr, with the same single warning. The run log differs only in the
  order of its `Sorted:` lines, which is not the update: the same binary run
  twice over AdguardFilters orders those 162 lines differently as well, files
  being sorted in parallel, while naming the same files and writing the same
  output. Clippy is clean and 215 tests pass.

- Take the Actions that had stayed on Node 20. The runners now force
  `actions/upload-artifact@v5` onto Node 24 and warn about it, and the same
  holds for two more the warning did not name: `actions/download-artifact@v5`
  and `softprops/action-gh-release@v2` declare `node20` as well.
  `actions/checkout@v5` and `actions/setup-node@v5` already run on Node 24,
  and `dtolnay/rust-toolchain` is a composite action with no runtime of its
  own, so those stay as they are. Each bump is the smallest one that reaches
  Node 24 rather than the newest tag: upload-artifact v6 (v7 adds ESM and
  unzipped single-file uploads, which nothing here asks for),
  download-artifact v7 (v6 is still `node20` whatever its notes imply, and v8
  turns a digest mismatch into a failed run by default -- defensible, but a
  new way for a release to fail is not something to take on in passing), and
  action-gh-release v3, which is the Node 24 move and nothing else.

## [6.2.0] - 2026-10-29

- Fail `--validate-checksum` on a file that has no checksum line. A file
  named to that flag is one the caller says carries a checksum, so holding
  none is a failure: it is the state a truncated download leaves, and the
  state a list that never had `--add-checksum` run over it is in, and
  reporting it as nothing to check meant a list could ship unprotected with
  the run passing and nothing but a warning on stderr to show for it. It now
  reads `Checksum FAILED: <file> (no checksum line)` and exits 1, under
  `--quiet` as much as without it, since a failure the caller silenced is
  still a failure. An unreadable file already failed and still does, and a
  name matching no file is still not a failure, which is how one shared
  config can name lists that only some trees hold.
  `--validate-checksum-and-fix` is untouched: a missing checksum is what it
  is for, so it still writes one and exits 0. The stage is a function of its
  own now, `validate_named_checksums`, returning whether anything failed, so
  a test holds the verdicts rather than only a live run: correct passes,
  wrong fails, missing fails, empty fails, unreadable fails, one bad file
  among good ones fails the run. All four mutants are caught, and the exit
  codes were walked through on the built binary as well.

- Leave a list holding one checksum line. A file is meant to carry a single
  `! Checksum:`, but `--add-checksum` found the first one, replaced it and
  wrote the file back with any others still in place -- so a list that had
  somehow collected two came out of FOP with a stale checksum still sitting in
  it, and if the first line was already correct the run returned early and
  changed nothing at all. The line now goes back where the first one was and
  the rest go with it, and the run says how many it dropped rather than
  deleting them quietly. A file whose checksum is already right is still not
  written at all, mtime included; only a file that needs the change is touched.
  Output is byte-identical across the lists carrying a checksum, where there
  was never more than one. Three tests cover the shapes -- two lines, a
  duplicate under a correct first line, a duplicate on the last line -- and
  three of the four mutants are caught, the fourth being the notice itself,
  which no test reads here any more than it reads the existing ones.

- Drop a domain that another entry in the same list already covers. A cosmetic rule's domain, like a network rule's `domain=` entry, applies to the domain named and to every host under it, so `domain.com,sub.domain.com##.ad` hides on exactly the hosts `domain.com##.ad` alone does: adding `domain.com##.ddfdsfsd` beside an existing `subdomain.domain.com##.ddfdsfsd` now leaves the one rule, where before the two merged into a list carrying both. An exclusion is what gives a longer entry something of its own to say -- `domain.com,~sub.domain.com` does not apply on the subdomain, and `~sub.domain.com,deep.sub.domain.com` puts the rule back on one host under it -- so the nearest listed ancestor decides, which is how a blocker resolves a host against the list to begin with: an entry goes only when the closest entry above it carries the same `~`. A domain listed both ways (`a.com` beside `~a.com`) leaves no ancestor polarity to read, so that list is left alone, and an entry whose hosts no comparison of labels can predict -- `example.*`, a regex, or AdGuard's `example.com>>` -- neither covers another entry nor is covered by one.

  Where the prune runs is the whole of the design. A rule's own list is pruned when the rule is tidied; a line the merge wrote is pruned once, after the merge is finished with it. Pruning as the domains come together does not survive the two merge paths: the pairwise chain merges step by step and the linear path in one go, so a list that is prunable at one step but not at the next -- `a.com,s.a.com` until a `~b.com` meets the `b.com` further along -- comes out differently depending on which path ran. The fuzz that holds those paths equal found precisely that case; its domain pool had never held a parent and a child, which is why the question had not come up before. It holds four now, the reference states the rule independently and the slow way, and a counter fails the test if fewer than 500 of the 25,000 groups reach a prune. Handing a half-merged chain from the recorded path to the linear one loses the fact that its first line was merged, which would leave that line unpruned; the handover now says so, and mutants of it in both directions are caught.

  Across the list snapshots it drops 231 entries from 190 rules: 129 in AdguardFilters (`m.news.de` under `news.de`, `lady.mail.ru` under `mail.ru`), 35 in uAssets, 26 in easylist and none in listefr. Every one was checked against an independent implementation of the rule -- no entry dropped that what remains does not cover, no line changed outside its domain list, no coverable entry left behind -- and the second pass over the output changes the same 11 files it changed before, so nothing here adds to the non-idempotency AdGuard's lists already have. Looking only at lines a merge wrote is what keeps it free: pruning every written line cost 15% of the sort, where this is 0.086s against 0.084s on 281k lines of AdguardFilters and 0.032s either way on 254k lines of easylist. `--no-drop-covered-domains`, or `no-drop-covered-domains = true` in `.fopconfig`, keeps every entry as written; it is a per-file option too, so one `[filename]` section can opt out while the rest of a tree does not. It reaches all three places a domain is dropped, which a test shows by sorting one file both ways, and the fuzz runs the merge with it off against the unpruned reference as well. Turned off, output is byte-identical to released 6.1.1 across AdguardFilters, uAssets and easylist -- the option restores the old behaviour exactly, rather than merely keeping the entry -- and left alone it is byte-identical to this entry's own first commit. The command line's side of it is a function of its own now, `sort_config_from`, so a test can hold what an argument maps to instead of only a live run. Clippy is clean, 211 tests pass, and 19 of the 20 mutants of the new code are caught; the one that lives is the per-file config rebuild inside `process_location` copying the flag through, which no test reaches, and which was checked by running the binary with the flag, with the option in a `.fopconfig`, and under `--show-config` -- including the handover, the fast path, and the drop that reaches the PR description.

## [6.1.1] - 2026-10-24

- Take `rustyline` 19 and the nine compatible updates on offer, and hold `similar` at 2 again. rustyline 19 is the only major bump worth having: it compiles unchanged, the lock file stays at 57 packages with the same crates behind it -- `nix` 0.31, `radix_trie`, `home`, `utf8parse` and the rest, nothing added -- and the binary grows 64 bytes. The commit prompt was driven over a pipe to cover `DefaultEditor::new` and `readline`, which prompted, accepted a comment, committed and pushed; arrow-key history on a real terminal remains the one path nothing here can exercise. `similar` 3.2.0 is held for the reason 6.1.0 held 3.0, re-measured rather than taken from the note: 3,403,664 bytes against 2,997,904, so 405,760 bytes and 13.5% of the binary `install.js` downloads, for no behaviour anyone has asked for. The rest are routine -- `cc` 1.4.7 to 1.10.0, `libc` 0.2.189 to 0.2.191, `zerocopy` 0.8.57 to 0.8.63 and six others. Output is byte-identical to released 6.1.0 across AdguardFilters and uAssets with the same warnings, 200 tests pass, clippy is clean.

- Sync before a push by fetching and rebasing onto the upstream, rather than by `git pull --rebase`. That command works in two steps with FETCH_HEAD between them -- the fetch writes every ref it brought and marks the ones to merge, the rebase reads them back -- and the file is shared and unlocked. A second git fetch in the same repository landing in the window leaves two refs marked for merge and the pull dies with `fatal: Cannot rebase onto multiple branches`, which is what easylist hit: those lists are sorted by loops that run several scripts over one clone, and two of them overlapped. Raced against a single concurrent fetch the pull failed in 59 of 60 rounds; fetch and then rebase, 0 of 60, a remote-tracking ref being read in place of the file. Nothing was at risk either time -- this pull is advisory, the push follows regardless, and the commit landed -- but the run skipped its rebase and logged a fatal that reads like a lost commit. All four sync sites move together: before a push, before each of the two commit paths, and in the retry after a rejected push, the last three keeping `--autostash`. `git rebase` words a missing upstream differently from `git pull` ("no upstream configured for branch" against "no tracking information"), so the retry path's detection is widened, and the `--set-upstream-to` advice that `pull` printed itself is now printed by FOP; both were checked by running a branch with no upstream through both paths. Output is byte-identical to released 6.1.0 across AdguardFilters and uAssets with the same warnings, 200 tests pass, clippy is clean. The new test holds the shape rather than the race, for want of a way to hold the race: it needs a second process inside a sub-millisecond window, and the states that reach the same refusal without one are either overwritten by the sync's own fetch before anything reads them or -- naming two merge refs in config -- refused by `git push` as well, which releases nothing. So it asserts that the sync does not go through `git pull`, the command that reads FETCH_HEAD back. Putting `pull --rebase` back fails it; the two existing pull-and-push tests stay green under that same mutation, which is why it exists.

## [6.1.0] - 2026-10-15

- Know AdGuard's `$path=`, so `--remove-bad-rules` stops deleting a rule that carries it. `path` was missing from `KNOWN_OPTION_PREFIXES`, so a newly added `||example.com^$path=/ads` was reported as "unknown option: path=/ads" and deleted under `--check-rules-on-add --remove-bad-rules`, silently. Nothing in the lists we sort was being lost: every one of the 290 `$path=` occurrences in AdguardFilters is the `[$path=...]` rule-list prefix, which takes a different path through the sorter and was never at risk. The basic-option form is equally valid though, and nothing stood between it and the deletion. Prefix only -- the sole bare `$path` occurrences in the corpus are inside comment prose, so `KNOWN_OPTIONS` stays as it is.

- Fix four faults in the addition checks, two of which refuse a commit with nothing the caller can pass to get past it. A line that both checks speak about blocked the commit for good: one line gets one reason, so where a standard check flagged it the bare-word check stayed quiet, and a word with no vowel is `is_bare_token` advice as well as a bare word. Advice is never removed, and the re-check afterwards asked only "is this a bare word?", counted the line it had just been told was kept, and called it a removal failure; no flag cleared it. The re-check now honours the same rule intake does. The bare-word check was also silenced by an unrelated file -- `already` was keyed on the line number alone, and `additions` spans every file a diff touches, so a problem at `a.txt:3` silenced the bare word at `b.txt:3`, which was then never reported and never deleted while the re-check still counted it and refused without naming it, so a re-run never converged. Keyed on file and line together now, through one helper both sites share. `remove-non-domain-on-add = true` in a config file did nothing, the CLI arm turning on `check_rules_on_add` itself where the config arm did not; that now lives in `Args::removal_implies_checking`, which the parse calls once, covering every route a flag can arrive by. And a zone-id address was not an entry: `fe80::1%lo0 localhost` is how macOS writes localhost, `%` was not in the address byte set, so the line was mangled, deleted outright under `--localhost`, and -- recognition asking that every rule be an entry -- one such line stopped a whole hosts file being read as one. The zone is scanned separately and left off the parse. `%` is tested on the bail-out branch rather than beside the separator, so a rule bailing on its first non-address byte pays nothing for it: at the separator that cost 2.1% of a 200k-entry sort, faster in 7 of 24 rounds; on the bail-out it is 3.7% the other way, faster in 20 of 24.

- Give `#?#` back to `--abp-convert`, and promote at the separator rather than at the first `##`. The flag stopped emitting `#?#` in 5.5.0 on the reasoning that uBO reads plain `##` for the `:has-text()` rules it produces and that `#?#` and `#@?#` are a matched AdGuard pair. Neither half holds: uBO reads `#?#` natively -- `extFlagsFromAnchor` maps `?` to `AST_FLAG_EXT_STRONG`, and uBO errors that a filter "requires '#?#' separator syntax" where one is needed -- and ABP reads it for element hiding emulation, easylist's own `easylist_specific_hide_abp.txt` carrying 268 of them. `##` is the uBO-only spelling of the three, so either flag promotes a hiding rule now; `#@?#` stays with `--adguard-convert`, that one really being AdGuard's alone, ABP having no exception form for extended selectors. A list with `abp-convert = true` has been getting `##` since, 6.0.0 included -- easylist has one rule in that state, and it is the only output this changes. The promotion also rewrote the first `##` in the line rather than the separator, which a selector can hold too, so `#@#[data-x="##"]` had its attribute value rewritten and its separator left alone; guarding HTML filtering by `contains("##^")` missed `#@#^` the same way, and uAssets has two rules that `--adguard-convert` was turning into `#@?#^`, a separator that does not exist. Both now go through `find_cosmetic_separator`, the scan that already existed inside `combine_has_text_rules`, which reads what the separator is before deciding and which the merge site now shares.

- Recognise a hosts file and keep its entries intact. `filter_tidy` strips whitespace from anything that is not a cosmetic rule, so `0.0.0.0 keep.com` became `0.0.0.0keep.com`. That held in every mode, and silently -- nothing downstream reads a mangled entry as an error -- so one `fop .` over listefr, which carries `hosts.txt` beside `liste_fr.txt`, rewrote all 6079 of its entries. The guard against it existed but sat inside `if config.localhost`, reachable only when the caller already knew to pass the flag, and `--localhost` is no answer for that repo either: it deletes every line that is not an entry, which is 12,035 of `liste_fr.txt`'s 13,818 rules. Two changes, deliberately separate. An entry is now kept as written in every mode, guarded on the line rather than the mode and ahead of every rule check, which is what makes the corruption impossible -- it holds even in a file that is not a hosts file, which is where uBO's parser checklist was losing its nine entries. And a file whose every rule is an entry is read as a hosts file, which is what `--localhost` turns on: `#` as a comment, entries ordered by host. Without that a `####` banner parses as `##` plus an id selector and the run of entries under it stops being a section of its own, and a lone `#` line is removed by the line-length minimum. Recognition decides formatting, never deletion: `--localhost` drops a line that is not an entry, the caller having asserted the file's kind, and a guess must not delete a rule, so that half stays behind the flag. Every rule has to be an entry, not merely the first few, and `#` counts as a comment only when it is a `#` run or precedes whitespace -- reading a file as a hosts file licenses commenting out its `#` lines, so a list of `##.ad` rules with a few entries in it must not qualify. The scan stays cheap because a filter list disqualifies itself on its first rule, and it reads bytes the caller already holds. Hosts files are 2.8x faster besides, entries no longer being dragged through the option parser first. No change to EasyList, uAssets, AdguardFilters, the 1.76M-line corpus or test-lists.

- Read a hosts entry by its shape rather than by two known addresses. `0.0.0.0` and `127.0.0.1` are what a blocklist null-routes with, but a hosts file's own preamble is written in neither, so every other entry fell through to the tidier. The Debian and Ubuntu default block that StevenBlack's lists keep at the top carries `255.255.255.255 broadcasthost` and eight IPv6 lines; sorting a copy of this machine's `/etc/hosts` turned all ten of its entries into `::1ip6-localhostip6-loopback` and the like -- the Docker entries too, since `192.168.1.142` is no more one of the two addresses than `::1` is. Recognition made it worse rather than catching it: a file qualifies only if every rule is an entry, so the preamble disqualified the file it belongs to. An entry is now an IP address, whitespace, then a hostname. The scan for that whitespace doubles as the test that what precedes it could be an address -- an address is at most 45 characters and holds only hex digits, `.` and `:`, so `example.com##div > p` stops on the `m` -- and only what survives is parsed, by `std::net::IpAddr`, which knows every form. Lines with several hostnames (`::1 ip6-localhost ip6-loopback`) and tab separators are kept as written, both of which the old check merged into one token. Not for uBlock Origin's sake: its parser takes those same two addresses and nothing else, and the `:: ab` cases in its checklist have been stale since 2020. This is what hosts files are, ad blockers aside. AdGuard over twenty interleaved rounds -0.641%, faster in 10 of 20; the 1.76M-line corpus -0.259%, faster in 8 of 10.

- Read a hosts file's banner comments as comments. Recognition counted a `#` line as a comment only where it was `#` alone, a run of `#`, or `#` before whitespace, so the banner styles a generated hosts file is written in -- `#=====`, `#Title: my hosts` -- looked like rules, one of them disqualified the file, and its comments were then whitespace-stripped, sorted in among the entries and stopped ending their sections, turning two sections into one block. `#` is the awkward character, opening a comment in a hosts file and a rule in a filter list, and the byte after it is most of what tells them apart: a cosmetic separator is `#`, optionally one of `@?$%`, then `#`, so none of those is read as a comment -- `##.ad` has to go on disqualifying a file, or a list of generic rules would be read as a file with no rules at all and a stray entry would carry it, whose rules this would then comment out. A bare word is the awkward case within that, `#ad-banner` being a legal substring rule, so a header is told apart by opening on punctuation or carrying a space; `##### AdAway #####` parses as `##` plus a selector and stays ambiguous, so it keeps disqualifying. The widening also drifted the checks away from the sorter: `tidy_rule` mirrors the sort so a rule is judged in the form it will be written, but it sees one line at a time and went on answering for the filter-list reading, and `--remove-bad-rules` deletes on its answer. `tidy_all` now tests each file once and passes the answer in through the config, which `tidy_rule` already honoured.

- Skip the banned-domain list in the rule checks, and correct the counts. `check-banned-list` names a registry of domains, not a filter list, and the checks read it as one: a bare domain per line is advice each time, so easylist's `cleaned-domains.txt` alone contributed 799 of a reported 911 findings. It is now excluded by a path-boundary match, so a list of its own named `my-cleaned-domains.txt` is still checked. The real counts for that tree are 112 findings, 103 of them advice and 9 defects.

- Stop a narrow removal flag failing over defects it was told to keep, and say which is which. `--remove-non-domain-on-add` removes only bare words; every other defect still needs `--remove-bad-rules`. But the re-read that follows a removal -- which exists so `commit -a` cannot pick up a flagged line -- counted every remaining defect as a removal failure, so a run given the narrow flag reported the `##` it had deliberately kept as "could not be removed", contradicting the line above saying it was kept, and returned false, which in interactive mode stops the commit. It now asks what the run was asked to remove rather than what is a defect, and asks about bare words on the same terms, which `check_as_sorted` cannot see. The summary is split to match: advice is legal as written and never removed, while a defect outside the flags given is neither advice nor a failure, and now says so and names the flag that would remove it.

- Add `--remove-non-domain-on-add`, which deletes an added line that is a bare word rather than a domain. A line such as `isCookiesAccepted` -- one argument of a scriptlet, pasted adrift -- is a legal rule: it blocks any URL containing that text, so nothing flagged it, and sorting filed it quietly among the rules. It is also indistinguishable from a deliberate substring rule, which is why the default is unchanged and this is opt-in. Two things keep it narrow. It judges additions only, as all the rule checks do, so the 112 bare-word rules already committed across easylist, uAssets, AdguardFilters and test-lists are never candidates. And a leading or trailing `-` or `_` exempts a line, which is how a substring rule is written: 103 of those 112 carry one. The other 9 are real rules too -- `728x90px`, `page_view_count`, `lj_bookmarklet` -- so the flag is for a list whose author knows they do not write that shape. It removes only what it flags; every other defect still needs `--remove-bad-rules`, and the existing guard that holds back a line which may carry a committed rule merged into it still applies.

- Decide a section's duplicates over borrowed lines, which is 5% of an easylist sort. Every section starts by dropping its duplicates, and the set was built by cloning each line into it: a line that survived was cloned for the set and the copy dropped, a duplicate was cloned twice, once for the set and once for the tracker -- on easylist, a copy of nearly every rule in the file made only to be thrown away. The answer is now taken over borrowed lines and applied afterwards. A set cannot borrow from a vector being drained, so it runs first and records which lines to keep, then the lines are moved rather than copied, which also hands a duplicate to the tracker instead of cloning it. Same set semantics, first occurrence wins as before, no hashing shortcut and so nothing that could drop a line to a collision. Worth 5.06% over sixteen interleaved rounds, faster in all sixteen; removing the deduplication outright -- wrong, but it bounds what the step can be worth -- is 6.15%, so this takes 82% of what was there. On a 1.76M-line randomised corpus it is 8 rounds of 12, which fits, that corpus holding few duplicates for the step to find. Nothing covered the step: breaking it so that every duplicate survives left the whole suite green, as did keeping the last copy rather than the first, which is the order `--no-sort` depends on, and as did dropping the record that `--pr-show-changes` prints. All three now fail.

- Split a network rule's options by scan rather than by `OPTION_PATTERN`, which is a third of the sort on real lists and two fifths on a merge-heavy one. The regex leads with `.*` and backtracks over every `$` in the line, and once the element patterns were gated it was the hottest thing in the program. `split_options` had already been written by hand for the addition checks, but it is not the same function: it tokenises on unescaped commas, so it accepts a value holding `\,` where the regex, reading a value as `[^,\s]+`, stops at the escape, decides the remainder is no option key, and declines the line. 282 rules of 2,619,918 across four corpora are shaped that way -- `$replace=` bodies, mostly -- and they take the sorter's no-options path today. So the logic is now shared and the sorter gets a variant that reproduces the regex exactly, verified as 0 differences over all 2,619,918 lines; whether those 282 rules ought to be sorted is a separate question from how fast the split is. Output is byte-identical to 6.0.0 across four corpora in all four combinations of `--parse-adguard` and `--alt-sort`. On the 1.67M-line corpus, 0.37141s to 0.25114s; on a 1.76M randomised set, 3.99734s to 2.41778s; faster in every round of both, with the ranges not overlapping. `OPTION_PATTERN` remains as the reference the test holds the scan to, now `#[cfg(test)]`.
- Consult the element patterns only for a line that could carry a cosmetic separator, which is 11% of the sort on real lists. They are the expensive kind of regex -- a lazy `([^/|@"!]*?)` and three capture groups -- which puts the regex crate on its backtracking and PikeVM engines rather than a DFA, and a profile of a real sort showed those two engines as the hottest functions in the program, above anything in FOP itself. Every separator they accept holds a `#`, bar AdGuard's `$$` and `$@$`, so a line carrying neither character cannot match; 78% of rules in a 1.58M-line corpus hold no `#`. `REGEX_ELEMENT_PATTERN` gets the same treatment from its own anchor: it is `^(/[^#]+/)...`, so a line not starting with `/` cannot match, and 97.7% of rules do not. Both guards are implied by the patterns they gate, so output is byte-identical -- checked across four corpora in all four combinations of `--parse-adguard` and `--alt-sort`, since the guard reads the mode. Re-profiling afterwards shows PikeVM gone from the top six entirely. On the 1.67M-line corpus, 0.38458s to 0.34237s over eight interleaved rounds, faster in all eight with the ranges not overlapping; on a randomised set where merging dominates and parsing is a thin slice, nothing measurable.
- Make mimalloc an optional feature, on by default, and train the macOS profile without it. rustc 1.99.0 segfaults a worker thread when mimalloc is the global allocator in a `-Cprofile-generate` build on Darwin, which took out the macOS job of the release build: it died 0.16s into the training sort with `EXC_BAD_ACCESS`, `KERN_INVALID_ADDRESS` at a bogus pointer on thread 1, having printed nothing. 6.0.0's release passed that same step three weeks earlier, so the three conditions were separated a cell at a time: v6.0.0's own tree crashes today, and macOS 15.7.9 crashes as well as 26.6.2, so it is neither the commits in this release nor the runner image; the uninstrumented binary sorts test-lists clean; 1.98.1 sorts clean on both trees where 1.99.0 does not; and dropping the allocator fixes it under 1.99.0. Linux and Windows train with mimalloc on 1.99.0 and are untouched. Only the training binary comes off it -- the one built to be run once for its counters and deleted -- so every shipped binary keeps mimalloc and keeps the profile. A profile is branch and call counts for FOP's own functions, which the allocator does not change: the default and `--no-default-features` builds sort AdguardFilters and uAssets to byte-identical output, matching 6.0.0, with 199 tests and clippy clean under each.
- Build the Intel macOS binary with the profile the job already has. The ARM binary is built with PGO and the Intel one was not, the comment giving the reason as the profile being gathered on an ARM runner. That does not follow: an instrumentation profile is branch and call counts keyed to the IR and applied before codegen, not machine code, and FOP has no `cfg(target_arch)` anywhere, so the IR the profile describes is the same shape for either target, and a function it does not cover falls back to the default heuristics rather than failing. The Intel build now reads the same `merged.profdata` the ARM build does, merged a step earlier in the same job, and with no `target-cpu` beside it: that binary is the baseline and has to run on any x86_64. On Linux, PGO is 10.6% on EasyList over sixteen interleaved rounds, faster in 15 of 16, and 5.5% on a 1.76M-line corpus, faster in 12 of 12; how much of that a cross-architecture profile carries is an open question this machine cannot answer, there being no macOS std here to cross-compile against, so the change is reasoned rather than measured.
- Take `base64` 0.23 and `rustyline` 18, and hold `similar` at 2. Everything semver-compatible was already current, so these are the three major bumps on offer. `rustyline` 18 drops 24 crates from the tree, 81 to 57 -- `rustix`, `errno`, `fd-lock`, `linux-raw-sys`, and a duplicate set of `windows-targets` and the nine `windows_*` arch crates that were each resolved at two versions -- and `windows-sys` collapses from three versions to the one this crate asks for. FOP uses `DefaultEditor::new` and `add_history_entry` and never reads or writes a history file, so the file-locking `fd-lock` was doing nothing for it; history is in memory for the session, seeded from the config. `base64` 0.23 costs nothing and changes nothing. `similar` 3 is held: it compiles unchanged and its diff output is byte-identical, but it adds 406KB -- 13.5% -- of its own code for no behaviour anyone asked for, and `install.js` downloads these binaries, so every user would carry it. Checked rather than assumed, the ABP checksum being what base64 is for: both versions validate the checksum `addChecksum.pl` wrote and recompute the same one over the same bytes, and the commit prompt driven over a pipe accepts input and commits, which covers `DefaultEditor::new` and `readline` but not arrow-key history on a real terminal. The sort is unmoved at -0.84% over fourteen interleaved rounds, faster in 10 of 14.
- Turn on ANSI escape processing for the console on Windows. FOP colours stdout and writes the escapes unconditionally: there is no terminal detection anywhere, and none of the 24 coloured writes checks whether anything will render them. A Windows console shows them only with `ENABLE_VIRTUAL_TERMINAL_PROCESSING` set, which Windows Terminal turns on for itself but the classic console does not, so there the banner and the headings came out as a literal `<ESC>[1m`. The `colored` crate set this mode itself; `owo-colors`, which replaced it in 5.3.0, does not, and nothing has set it since. `SetConsoleMode` is now called once at the start of `main`, on the stdout handle only, since stderr carries no colour. It is best effort: a redirected or piped stdout is not a console and has no mode to set, and failing is not worth reporting, the escapes then going to a file where they were going anyway. `windows-sys` supplies the three calls and was already in the Windows dependency graph, so the lock file gains one line and the build nothing. Every other platform gets an empty function.

## [6.0.0] - 2026-09-20

- Read the host off the front of a rule by scanning rather than by regex, which is 12% of the sort on real lists. `DOMAIN_EXTRACT_PATTERN` (`^\|*([^/\^\$]+)`) ran on 70% of network rules -- 860k of the 1.23M in a 1.67M-line corpus -- and `captures` built and filled a capture group for every one, to hand back a slice that skipping the leading `|` and stopping at the first `/`, `^` or `$` finds directly. Over 2.6M lines of four corpora the two agree on all but one: `|/nbsys3/fsyspp.js`, where the regex backtracks -- `\|*` giving up its `|` so the group can take it -- and calls the host `|`, where the scan says there is no host. Nothing downstream can tell, since a host of `|` is followed by a path, and neither form warns. Output is byte-identical across uAssets, AdguardFilters, test-lists and corpora of 1.67M and 1.76M lines. Five interleaved rounds: 0.44276s to 0.38887s on real lists, faster in all five; on the randomised set, where merging dominates and this is a thin slice of the work, 1% and inside the noise.
- Mention a dotless domain only where a typo could hide. Keeping such a rule rather than deleting it (below) came with a warning on every one, and on uBO-style lists that was 109 mentions for uAssets alone and 278 over four corpora, not one of them a typo. The shapes that cannot be one now stay quiet: a pattern that goes on to name a path or a wildcard (`||com/*/ModalEngage|`, `||com^*.php?*&r=&p=&g=|`), a host prefix ending in `-` (`||chamsocthe-`, `||re-captha-version-`), and a host left to `ipaddress=` (`||cc^$doc,ipaddress=15.207.81.128`) -- nobody mistypes a domain and then writes a path beneath it. What remains is a pattern that is nothing but the host, which is where a mistyped one hides, and there are 25 of those across the four corpora: whole-TLD blocks such as `||cfd^$popup,domain=multiup.io`, LAN names from uAssets' `lan-block.txt`, and single-label hosts such as `||appcodepnik^`. Only the mention changes; output is byte-identical across uAssets, AdguardFilters, test-lists and two corpora of 1.67M and 1.76M lines, and `--ignore-dot-domains` still silences the rest. The tests are also reordered to put the one that rejects nearly every rule first: a domain holding a dot. `IP_ADDRESS_PATTERN` went with it -- a regex run on every rule beginning `|`, which past that test cannot match at all, since `^\d+\.\d+\.\d+\.\d+` needs three dots and such a domain has none. Only the IPv6 `[` check remains, and the static is gone, being its sole use. The saving is real but below this machine's noise floor: ten interleaved rounds split six to four.
- Stop a `:has-text()` merge widening its siblings. Merging a group into one regex took the flags from whichever arguments carried them and folded the rest in under those, so `:has-text(/Protect your privacy/i)` beside `:has-text(Sponsored)` became `:has-text(/Protect your privacy|Sponsored/i)` -- and `Sponsored`, a case-sensitive match as written, began matching "sponsored" and "SPONSORED" too. The rule hid strictly more than the two it replaced. The old reasoning was that an author writing `/i` beside plain text meant it for both, but these are separate rules that merely share a base selector, written at different times and saying nothing about each other, and a cosmetic rule that widens itself on a sort is a false positive nobody asked for. Every argument must now already carry the group's flags, with no flags a set of its own: plain text folds with an unflagged regex, both being case-sensitive, and `/a/i` folds with `/b/i`, but `/a/i` with `b` is left alone, as `/a/i` with `/b/m` already was. Across five corpora two such pairs exist and only one is ever grouped -- a comment separates the other, so its rules never meet -- leaving one rule affected, uAssets' `torrentz2.*` hiding rule; AdguardFilters is byte-identical. An already-merged rule is left as it stands: the sort declines to merge, it does not split. Two tests pinned the old widening and are repinned to the same shapes.
- Stop a `$csp=` value holding a space from truncating the rule's last domain. When a rule's options do not match `OPTION_PATTERN` -- which `$csp=script-src 'self' *` and its kind do not, because the value carries spaces -- the whole rule, not just its pattern, reaches the wildcard tidying. Its leading `*` was already protected there; its trailing one was not, so the `*` closing the final `domain=` entry was read as pattern padding and popped: uAssets' `*$csp=script-src *,domain=isohuntz.*|...|myisohunt.*` came back ending `myisohunt.`, a host with a trailing dot that matches nothing, and `*$csp=script-src *,domain=torrentproject2.*` lost the only domain it had, leaving a rule that can never apply. The existing guard for a space before the `*` caught only the narrower `$csp=script-src *` with nothing after it. A trailing `*` is now left alone whenever the line carries an option separator, since there it belongs to an option's value; a pattern arriving on its own is trimmed as before. Two rules in uAssets and the same two in a 1.67M-line corpus are repaired; two lines in adblock-rust's test fixtures, raw URLs holding a literal `$` that the grammar reads as an option separator, keep a trailing `*` they used to lose. AdguardFilters, test-lists and a 1.76M-line set are byte-identical.
- Keep the spaces in a `reason=`, `uritransform=`, `urltransform=` or `ipaddress=` value. FOP strips whitespace from a network rule, holding back only for the options whose values carry spaces as a matter of course -- `csp=`, `header=`, `permissions=` and nine others. These four were missing, so `reason="Blatant scammers who are not related to GitHub or Gitcoin whatsoever."` was written back as `reason="BlatantscammerswhoarenotrelatedtoGitHuborGitcoinwhatsoever."`: five rules in uAssets' `badware.txt`, three elsewhere in a 1.67M-line corpus. `reason=` is free text and only documents why a rule exists, but the other three take a regex, where a space is part of what matches -- `ipaddress=/^1\.2\.3\.4 $/` stripped is a different address -- and none carries one in the lists today, which is why they are pinned now rather than after a list breaks. As with the options already listed, a rule carrying one of these keeps its options as written rather than sorted and expanded; that is the existing trade-off for not mangling the value.
- Recognise `top=`, which restricts a rule to the top context -- the URL in the address bar -- as `to=` restricts the destination. uBO added it in 2026 and uAssets' `filters-general.txt` carries two rules using it, which FOP called an unknown option: a warning while sorting, a defect under `--check-rules-on-add`, and a deletion under `--remove-bad-rules`. A near-miss such as `tpo=` is still caught.
- Read a line starting `# ` as a comment. Hosts files and the plain URL registries that ship beside filter lists comment with `#`, while FOP's comment character defaults to `!`. Such a line matches no cosmetic separator either -- every one of those is at least two characters -- so it fell through to the network-rule path, where its whitespace was stripped and it sorted as a rule: in uAssets' `filters/badlists.txt`, which is a list of other lists rather than a filter list, all 22 headings lost their spaces (`# Reek's Anti-Adblock Killer` became `#Reek'sAnti-AdblockKiller`) and alphabetised to the top of the file, away from the URLs each introduced. The whitespace must introduce something: `#foo` is left alone, since only `# ` is the hosts convention, and a lone `#` introduces nothing, so it is left to the line-length minimum that removes any other one-character line. A lone `!` keeps its pass, being the comment character itself and a section spacer 6,886 times over in the corpora, where a lone `#` does not appear once. `--comments=!,#` already covered this by hand. The addition checks follow: they skipped `!`, `[` and `%` but not `#`, so once the sort kept such a line a heading ending in `##` still read to them as a separator with no selector -- a defect `--remove-bad-rules` was free to delete, leaving the sort and the checks disagreeing about a line the sort now preserves. A domainless cosmetic rule (`##.ad`) is not a comment and is judged as before, as is a bare `##`. Output is byte-identical across AdguardFilters, test-lists and the rest of uAssets -- `badlists.txt` is the only file in any of them that changes -- and speed is unchanged. Sorting it still reorders its URLs and drops its blank lines, so a file that is not a filter list belongs in `ignorefiles`.
- Keep a network rule whose domain holds no dot, rather than deleting it. `||cfd^$third-party,popup,domain=multiup.io` blocks an abuse TLD outright, `||countly-` matches a host prefix and `||com/services/?rt=` a path under any `.com` host: all legitimate, and all dropped from the list with only a warning to show for it -- 11 rules in AdguardFilters, 11 in uAssets, 146 across a 1.67M-line corpus. A typo such as `||exmaple^` looks exactly the same to FOP, so it now keeps the rule and mentions it once, which `--ignore-dot-domains` silences; judging a newly written one is the addition checks' job, where the author is present. A TLD-only pattern (`.com`, `||.net^`), which matches every host beneath it, is still removed.
- Stop reading an AdGuard HTML filter's selector as an option list. `$$` and `$@$` open a selector, but in the default mode -- where those separators are not parsed as cosmetic -- what followed was taken for options, and FOP warned that `amp-consent` in `m.timesofindia.com,…$$amp-consent` was an option it did not know. The rule was written back untouched, so only the warning was wrong, and no flag could silence it: `--parse-adguard` sorts such a rule as cosmetic, but a list holding both kinds cannot always be sorted that way. Any line carrying a cosmetic separator is now left alone here. An unknown option on a network rule still warns; on the corpus only the two `$$` warnings disappear, and output is byte-identical across test-lists in both modes and the whole corpus. The test is loose in one direction: a network rule whose pattern holds `$$` keeps its options in the order written, rather than sorted. Adblock syntax gives no way to write that rule -- the first `$` opens the option list -- and none appears in 1.67M lines of real lists.
- Read git's push and pull messages in English whatever the user's language. FOP tells a lost push race (`fetch first`, `non-fast-forward`, `Updates were rejected`), a conflict (`CONFLICT`, `could not apply`) and a missing upstream apart by their text, which git translates under a non-English locale; there a lost race could read as some other failure and get one retry instead of five. The pull after committing, the retry's pull and both pushes now run with `LC_ALL=C`; every other git command keeps the user's language.
- Close five ways a repository could make FOP act against the user running it, as when sorting a checked-out pull request. A `.fopconfig` in the working directory could name the program run as git (`git-binary = ./script`, which then ran), or point `warning-output` or `output-diff` at any file, which FOP overwrote. From there `git-binary` is now ignored, `warning-output` must stay inside the directory -- judged with its folders resolved, since `logs/` could itself be a symlink out -- else warnings go to stderr, and an `output-diff` outside it is an error rather than silently becoming a real sort; the command line, `~/.fopconfig` and `--config-file` are unaffected. A symlink planted at a list's `.temp` or `.backup` name made the sort write over its target: every file FOP creates -- temp, backup, `--changed`, `.diff`, warnings -- now refuses a symlink and is created exclusively, and a list whose backup cannot be made safely is left unsorted. A list that was a symlink to a file outside the tree was read and rewritten into the repository as a regular file, ready for `commit -a` to publish; such links are now skipped with a warning, while links between lists in the tree still work. Output is byte-identical across 374 files in every mode, and speed is unchanged.
- Stop at a conflict in the pull after committing, and exit 1 whenever a commit could not be published. When another push had edited the same lines, the `git pull --rebase` after the commit stopped mid-rebase, but FOP only warned that the pull had failed and pushed anyway: from a detached HEAD that failed, then the retry's pull failed on the unmerged files, and the advice never mentioned a conflict. It now says so, pushes nothing, and prints how to finish the rebase. A rebase conflict in the retry, a push that still failed, and a push failure with `--no-rebase-on-fail` all exited 0, so a script driving FOP could not tell its commit had not landed; they now exit 1, once the run is otherwise complete. The retry's check for an unresolved merge also no longer says "nothing was committed", since by then the commit exists.
- Explain a push that lost a race, and retry it until it lands. When another push reaches the branch between FOP's pull and its push, git rejects it (`fetch first`, `non-fast-forward`, or GitHub's `cannot lock ref ... is at X but expected Y`). `--rebase-on-fail` already rebased and pushed again, but git's raw rejection was printed first and, under `--limited-quiet`, the retry's own messages were suppressed along with the directory listing, so a commit that had been published read as lost. FOP now says what happened ("Push rejected: the remote branch moved on ... Rebasing and retrying"), shows the outcome and the commit link unless `--quiet` is set, and tries up to five times, since a busy branch can win the race again. Any other push failure is still shown as git reports it.
- Take a checksum over a list exactly as it stands. FOP appended a final newline before hashing, while ABP's reference script hashes the file as it is, so for a list that does not end in a newline the two disagreed and `--validate-checksum` computed a value no other validator would. A file FOP has sorted always ends in a newline, so this showed when checking lists FOP did not write; files ending in one are unaffected. eyeo's `exceptionrules.txt`, `abp_anti_cv.txt` and `adblock_premium.txt` all end without one; FOP now computes for them what the reference script does. Their published checksums still do not validate, because eyeo computes them with the `! Version:` line left out.
- Make `--benchmark` time the sort, and only the sort. It ran as a dry run, which writes each sorted file out, reads it back and builds a full unified diff against the original; the diffs were never used, but on a heavily reordered list building one took far longer than the sort -- AdGuard's 166k-line base list ran for over 20s a pass, against 0.17s to sort. A benchmark run now stops once the file is sorted. It also wrote to the lists it was measuring: `--add-timestamp` and `--add-checksum`, from the command line or `.fopconfig`, still ran after each pass. So did they under `--output-diff` and `--output`, which promise to leave the files untouched; no dry run writes them now. The timing itself: one untimed warm-up run absorbs regex compilation and thread start-up, then N runs (`--benchmark=N`, default 5, where it was a fixed 3), reported as median, min and max with throughput from the median, alongside the thread count. The checks on git additions no longer run inside it, and each warning is printed by the warm-up alone rather than once per run.
- Keep an escaped comma inside a uBO scriptlet argument. `\,` is a comma within an argument, but the `+js()` spacing fix split the arguments on every comma, so an escaped one gained a space and the argument changed. `trusted-set-local-storage-item, cookieConsent, necessary\,preferences` stored `necessary\, preferences`; `rpnt`, `nostif` and `m3u-prune` rules had spaces put into their regexes and needles. 18 rules in the uBO snapshots were altered, in every release since 4.3.2. `--convert-trusted` now splits the same way, so a `\,` in a cookie's name is no longer read as the start of its value. Escapes are counted as uBO counts them — an odd run of backslashes escapes the comma, so `\\,` is an escaped backslash before a real separator — for option values too, and a rule quoting an argument in backticks, the third quote uBO accepts, is left as written like one using `"` or `'`.
- Keep the rule an AdGuard hint applies to directly below it. `!+ PLATFORM(...)`, `!+ NOT_PLATFORM(...)` and `!+ NOT_OPTIMIZED` apply to the next line only, but a hint is a comment, so the rules below it were sorted as a section, and another rule could move under the hint. In AdGuard's own lists 30 of 2,515 hints ended up over a different rule. One was an exception limited to iOS and Safari: `gpt.js` moved out from under it, so it applied on every platform, and `pagead/managed/` took its place. The rule after a hint is now tidied as usual but neither sorted nor merged, and the rest of its section sorts as before. A chain of hints or a blank line still targets the next rule; any other comment ends the hint.
- Keep the arguments of `:matches-property()`, `:matches-css-before()` and `:matches-css-after()` as written. They are regexes, but they were tidied as selectors, so `/__adv+/` became `/__adv + /`, as happened to `:contains()` before. No rule in the current snapshots was affected.
- Stop `--pr-show-changes` recording every domain merge in full. Each pairwise step was kept with both rules and the merged line, which on Eyeo's `exceptionrules.txt` means hundreds of copies of lines growing past 500k characters — 372 MB at peak against 98 MB without the setting — and it kept that mode on the step-by-step merge, at 6.2s. The PR description lists 40 and counts the rest, then cuts the whole text to 1,700 characters, so almost none of it was ever used. The steps it can list are now kept in full and the rest only counted, merged in one pass: 0.94s and 99 MB with the setting on, level with it off, and the description reads as before, its "… and N more" drawn from the count.
- Merge a run of rules sharing a selector or pattern in one pass. Each rule was tried against the merged line so far, re-parsing it, rebuilding its domain set and re-sorting it every time, so the cost grew with the square of the group: Eyeo's `exceptionrules.txt`, whose Acceptable Ads rules carry thousands of domains, took 6.2s, nearly all of it merging. A run now gathers its domains once and sorts and joins them at the end: 0.83s, and peak memory from 147 MB to 96 MB. Output is byte-identical — across 374 files in the default, `--alt-sort` and `--parse-adguard` modes — and a fuzz test holds both paths to the previous implementation, kept verbatim in the tests. A rule whose domains could make the shortcut differ, such as one holding `#`, `$` or `=`, or one also named in its own options, still takes the pairwise step, as do the steps `--pr-show-changes` lists in the PR description, which are recorded one at a time.
- Stop refreshing a timestamp over a rule that mentions one. Any line holding `Last modified:` or `Last updated:` counted as the timestamp line, so with `--add-timestamp` a rule such as `example.com##div:has-text(Last updated:)` was replaced by `! Last updated: <now>` and lost — while sorting, within the first ten lines of any section, since the window restarts after each comment; and when adding one to a list without a timestamp header, anywhere in the file. Only comments now qualify: `!`, or `#` not opening a cosmetic separator (`##`, `#@#`, `#?#`, `#$#`, `#%#`), plus a hosts banner such as `## Last updated:` when the timestamp comes first, since no selector begins with that text. Header timestamps refresh exactly as before across the test-lists snapshots and a 1.67M-line corpus.
- Stop the `$option.option` typo fix rewriting cosmetic rules whose domain list mixes plain and regex domains. A regex domain ends in `$/`, which read as an option marker, so uAssets' `…(?:com|xyz)$/##+js(acs, Math.random, …)` became `Math,random`, splitting the scriptlet's argument. The fix now applies only to lines with no cosmetic separator, which is how ABP, uBO and AdGuard themselves decide a line is a network rule. The narrower test it replaces, introduced in 5.4.0, existed to repair a network rule carrying `##` in its URL path; no such rule can match anything, and none appears in 2.2M lines of real lists, so a line like that is now left as written.
- Keep the spaces in a regex network rule that carries options. Only a regex with no options was recognised, so AdGuard's `…([a-z]+=[^&=? ]*&)*id=…/$script,third-party` had its character class rewritten to `[^&=?]`, which also matches spaces. The same held for `@@/…/` exceptions. Both in 5.5.0 as well.
- Keep the spaces in an AdGuard `$extension=` value. It names a userscript exactly, and the sort stripped its spaces, so `@@||usanetwork.com^$extension='AdGuard Assistant'` became `'AdGuardAssistant'`, which names nothing: the exception silently stopped applying. Seven rules in AdGuard's allowlist were affected, in 5.5.0 as well.
- Treat an empty path option as unset. An empty value was read as the path `""`, so the option counted as present with an unusable path: a bare `warning-output =` — as the sample configuration in the README ships it — sent every warning to a file that was never written, so none were shown; an empty `output-diff` switched on dry-run and nothing was sorted; and an empty `check-banned-list` warned on every run that it could not load its list. This affected `warning-output`, `output-diff` and `check-banned-list` in `.fopconfig`, in 5.5.0 as well. On the command line an empty value is now an error, exit 2, rather than being dropped: `--output-diff="$UNSET"` asked for a read-only diff and `--check-file="$UNSET"` for one file, and treating either as unset would sort and rewrite the whole repository instead.
- Keep an escaped comma inside an option value. `\,` is part of the value — `$permissions=sync-xhr=()\,camera=()` is one option — but the option list was split on every comma, so sorting reordered the halves into `$camera=(),permissions=sync-xhr=()\`, leaving a dangling backslash and a broken rule. This happened on every sort, in 5.5.0 as well.
- Add `--threads=N`, and a `threads` line in `.fopconfig`, for the worker pool. It was reachable only through `RAYON_NUM_THREADS`, which is rayon's variable rather than fop's and cannot be set for one invocation without exporting it. `--threads` takes precedence over the variable, and either overrides the default cap: 8 is a default chosen for the workload fop is usually pointed at, not a limit on what may be asked for. A value below 1 or not a number is rejected with exit 2; an absurd one is held to 1024, so a typo cannot try to spawn a thread per digit. `--show-config` now reports the pool that will actually be built and where the number came from, rather than re-deriving it — it used to print `auto (capped at 8)` while `RAYON_NUM_THREADS=16` was in force — and credits the variable only when its value parsed, so a malformed one reads as `auto` instead of sending someone to inspect an environment that had no effect. Measured on 32 cores over the EasyList repo (159 files, 197k lines): 1 thread 0.180s/39 MB, 4 0.062s/89 MB, 8 0.046s/126 MB, 16 0.039s/202 MB, 32 0.039s/300 MB. Output is identical at every count.
- Stop `filter_tidy` allocating to test for a byte. Deciding whether a rule carries an option whose value may hold spaces built `"$name"` and `",name"` for each of eleven names and searched for them — twenty-two `String` allocations per network rule. It now scans for the name and checks the byte before it, and since the answer only matters when the rule holds whitespace, which almost none do, the cheap test gates the expensive one instead of running after it. Around 2% on a 59,812-rule network-only corpus, with output byte-identical across 327 corpus files.
- Keep AdGuard's noop modifier intact. `$_____` is a run of underscores carrying no meaning, used to keep a long rule readable. `filter_tidy` normalises `_` to `-` in an option name for the sake of `redirect_rule`, and applied to a name that is nothing but underscores it produced `-----`, which is not an option at all — all 27 occurrences in AdguardFilters were rewritten that way. `is_known_option` did not recognise it either, so the addition checks called it an unknown option, which is a defect and so one `--remove-bad-rules` deletes. The corpus escaped that only because those rules are long enough that the option list fails to parse and the check is skipped; a short one such as `||example.com^$script,__,domain=site.example` was flagged. It is now recognised by shape, since the run can be any length.
- Treat `:contains()` as extended syntax, as `:has-text()` already was. The two are the same construct under AdGuard and ABP's respective names, but only one was on the list, so `:contains()` arguments went through selector tidying. Three AdGuard rules were being broken outright, because `+` in the argument was read as a sibling combinator and padded: `:contains(/^\u00A0+$/)` became `:contains(/^\u00A0 + $/)` and `:contains(/^ad\s+$/)` became `:contains(/^ad\s + $/)`, turning a "one or more" quantifier into a literal space-plus-space, and `:contains(Реклама 18+.)` had its literal text changed. The cost is that selector whitespace is no longer normalised in the 3,003 AdGuard rules using it — three lines in that corpus keep spacing fop would have tidied — which is the right side to err on when the alternative is rewriting an author's regex.
- Do not lowercase a `:` that is not a pseudo-class. `PSEUDO_PATTERN` matches any colon followed by letters holding an uppercase, which caught two shapes that must keep their case. An escaped colon is a literal one in an id or class name, both case-sensitive: AdGuard's `###js\:cookies\:barInitWrapper` became `barinitwrapper`, and the Tailwind class in `##...lg\:max-w-homepageContent` became `homepagecontent`. A colon opening a regex group — `(?:`, `(?i:`, `(?-is:` — is regex syntax: `:contains(/^(?:Reklama$|...)/)` became `/^(?:reklama$|...)/`, silently changing which text the rule matched. The backslash run is counted rather than merely tested, because an even run escapes the backslash and leaves the colon live, so `div\\:HOVER` really is a pseudo-class and is still lowercased. The replacement is applied by byte range rather than `replacen`, so a name occurring more than once is lowercased where it was found instead of at its first occurrence. `UNICODE_SELECTOR` is tested only once a candidate has survived the guards, rather than on every element rule.
- Keep the spaces in an `$addheader=` value, which `$header=` did not cover: that match is on `$header=`/`,header=`, so `$addheader=response:set-cookie:x=c; path=/; max-age=21600` was rewritten into `...x=c;path=/;max-age=21600`.
- Do not flag an unanchored hostname that carries options. Writing `$csp=` or `$redirect-rule=` is not done by accident, and the author who wrote one chose the matching as well. ABP's anti-circumvention list publishes 13 such rules (`billboard.com^$csp=script-src-attr 'none'` and friends) and uAssets another in `host-cdn.net^$image,redirect-rule=32x32.png,...`; all were flagged, and since `--remove-bad-rules` deletes advice along with defects, all were deleted. Mash is still flagged with or without options — a dotless, vowel-less token is nobody's deliberate choice — and the bare forms the check exists for, `example.com^` and `exa mple.com^`, carry no options and are caught where the whole line is the pattern.
- Do not read an ABP snippet as a CSS selector. `#$#` is two unrelated things: AdGuard injects CSS with it, which is selector-shaped and worth balancing, while ABP invokes a snippet, whose arguments hold regex literals and quoted strings where a bracket is data rather than syntax. Four snippets in the anti-circumvention list read as "unbalanced brackets in selector" and were deleted — a `\(` inside a regex, `[^>]` inside an XPath. The two are told apart by the opening: a CSS injection opens on a selector and carries a ` {` block, a snippet opens on its name. Testing the opening rather than a trailing `}` keeps a truncated injection catchable, and testing ` {` rather than any `{` keeps a snippet whose argument holds one — pluto.tv's regex quantifier `{1,2}` — from reading as CSS.

- Never commit over an unresolved merge. The pull fop runs before committing uses `--autostash`, and `git pull --rebase --autostash` exits 0 when popping the stash conflicts — it reports "Applying autostash resulted in conflicts" and leaves markers in the files. The result was discarded, so `commit -a` swept those markers into the commit and pushed them, printing `Commit successful` over the top. fop now checks for unmerged paths after that pull, and after the rebase in the push-retry path, and stops with instructions instead — exiting non-zero, so a script driving fop can tell a refusal from a clean run.
- Stop `--localhost` mode mangling hosts entries. The space between IP and host is the syntax, and `filter_tidy` strips whitespace from anything that is not an element rule — so `0.0.0.0 keep.com` was written back as `0.0.0.0keep.com`, breaking every hosts file fop sorted in that mode, 5.5.0 included. Such a line is now passed through as written. With `--remove-bad-rules` the consequence was worse: the mangled line reads as a bare domain, so the checks flagged it and the whole file was emptied.
- Keep the spaces in a `$header=`, `$responseheader=`, `$requestheader=` or `$permissions=` value. `filter_tidy` strips whitespace from network rules, which is right for `|| x .com ^` and wrong for `content-type:text/html; charset=utf-8` — the rule was silently rewritten into something that matches differently. `$csp=` and the others already on that list are unaffected.
- Do not suggest an option as the correction for itself. A bare `$requestheader` is wrong because it needs a value, and "did you mean requestheader?" says nothing.
- Recognise `$requestheader=`. It is live in uAssets `filters-2026.txt` and an unknown option counts as a defect, so the rule was one `--remove-bad-rules` would delete and `--ci` would fail on.
- Treat a space in a pattern as advice rather than a defect. `filter_tidy` already strips such spaces on the sorting pass, so fop repairs the rule losslessly — failing CI over it, or deleting it, was wrong. The wording no longer claims the rule cannot match: ABP normalises spaces out of network filters, so it does match there.
- Require an anchor to be followed by rule text, and never judge a regex filter on its spaces. `@@ -3,6 +3,9 @@` in a patch, `| Option | Description |` in a table, and `@@/^https?:\/\/[^ ]+\/ads\//$script` were all read as rules with a space in the pattern.
- Flag a space in the pattern of a standard adblock rule (`||exa mple.com^`, `@@||exa mple.com^`, `exa mple.com^`). Across 609k lines of EasyList and the region lists not one rule has a space there, so such a rule can never match. Spaces elsewhere are left alone: all 41 rules in those lists with a space in an option value are `$csp=` directives, and cosmetic selectors, hosts entries and comments carry them routinely. Limited to lines that open with `||`, `|` or `@@`, or end in `^` — a `^` mid-string is a regex anchor in someone's shell, not a separator — and only where the pattern half is known: a rule whose option list does not parse, such as a uBO `$replace=` carrying HTML, gives no way to say where the pattern ends.
- Treat `+++` as a file header only before a hunk begins. A rule reading `++ b/other.txt` arrives in the diff as `+++ b/other.txt`, and taking it as a header dropped the rule, shifted every later line number, and repointed the parser at a file the commit never touched — which `--remove-bad-rules` would then have gone looking in.
- Report nothing from a combined diff (`diff --cc`, emitted while a merge is unresolved) rather than wrong lines: its two status columns and `@@@` hunk headers are not parsed here.
- Share the diff reader with the `--ci` banned-domain audit instead of keeping a second copy. That copy had drifted: no `--no-color`, so a colourised diff made the audit pass having read nothing; `+++` read as a header, so a rule beginning with `+` escaped the check; and no handling for a quoted non-ASCII path.
- Fix a rule beginning with `+` being dropped from the diff and shifting every finding after it. Such a rule reaches `git diff` as `+++...`, which the parser mistook for a `+++ b/file` header — so it was never checked, and because it also left the line counter behind, later findings named a line one too low and the content check that guards removal rejected all of them (`the line no longer matches what was flagged`, `Removed 0 line(s)`).
- Recognise a rule's option list by scanning rather than with `OPTION_PATTERN`. The regex leads with `.*` and cost around 650ns on a rule carrying options, against 15ns for the byte paths — roughly half the cost of checking an added line, for one regex. Behaviour is unchanged — the scan is held to producing the same split as the regex, and agrees on all 609k lines of EasyList and the region lists as well as on the awkward shapes those do not contain. 50ns per rule overall, down from 92ns.
- Flag an unanchored pattern that reads as nothing at all (`fdfdgfgdgfd^`, `fdgfgdfgd`, `fdgfgdfgd$third-party`), with or without a trailing `^` and past any leading `-`, `+` or `_`: six or more letters, no digits or punctuation, and not one vowel. Those leading characters are boundary markers rather than syntax, so mash could otherwise escape by wearing one; they are stepped over for this test only, since `-ad.com^` keeps its boundary deliberately. It matches that text anywhere in a URL. The bar is deliberately narrow — the form as a whole appears nowhere in 609k lines of EasyList and the region lists, but that only means it is unused, and `doubleclick^`, `prebid^` or `300x250^` are patterns someone could reasonably write. Reported in its own words rather than as a missing `||`, since there is no host to suggest anchoring.
- Say which thing is missing when the rule checks cannot run. fop looks for `.git` in the directory it is given, so running it from a subdirectory found no repository — but the warning blamed git, which was working fine.
- Run the addition checks before the timestamp and checksum passes. Those hash the file body, so removing a line afterwards left the checksum describing content that was no longer there — and with the removal now followed by a commit, that invalid checksum would have been published.
- Leave the flagged lines in place under `--output`, `--output-diff` and `--benchmark`: those ask for a report, and the sorter already writes nothing in that mode. The run still stops at the prompt, so a dry run cannot commit the rules it declined to remove.
- Make `remove-bad-rules` in `.fopconfig` imply `check-rules-on-add`, as the command-line flag already did. On its own it left the checks off and so did nothing at all.
- Restrict the checks to the files `--ignore-all-but` selects, so a run told to touch one file cannot rewrite every list in the repository's diff.
- Treat a diff that cannot be read as a failure rather than as "nothing was added", both before and after removing lines. The earlier code turned it into an empty list, which would have reported a clean bill of health for a check that never ran and could have committed the flagged lines.
- Run the addition checks in sort-only mode (`--no-commit`, `--just-sort`) as well. They were inside the commit flow, so the flags were accepted and silently did nothing; repository detection, which the commit flow also gated, now happens whenever the checks are on. Without a commit to gate there is no prompt — findings are reported, and `--remove-bad-rules` still removes them.
- Flag a host rule that lost its `||` anchor (`rbush.shop^`, with or without options). Only when the pattern carries a `^`: a hostname with options and no separator is a substring pattern, and whole files are written that way — `easyprivacy_general_emailtrackers.txt` holds 319 unanchored rules and not one anchored one. It is legal and matches the name *anywhere* in a URL, so it also blocks `lampedburbush.shop` and anything else ending in it — over-blocking that stays invisible until a site is reported broken. Reported as advice, never deleted, since the fix is to add the anchor. Deliberate uses barely exist: across 609k lines of EasyList and the region lists there was one, itself a typo (`arketing.indianadunes.com^`, missing its leading `m`).
- Merge a `:has-text()` group carrying regex flags, keeping them: `/a/i` with `/b/i`, or with plain `b`, becomes `/a|b/i`. One flagged argument sets the flags for the whole group, which does widen the plain text — `Sponsored` beside `/…/i` becomes case-insensitive — and is what writing `/i` next to it means. Two different flag sets have no single form to merge into, so `/a/i` with `/b/m` is left alone, as is an empty alternative (`/foo|/`, which matches everything, so dropping it narrows the rule). A lone `/` is no longer treated as a regex either — slicing it panicked and aborted the whole sort.
- Merge `:has-text()` rules for `##` only. Everything else is left alone, and the scan stops at whichever separator comes first rather than stepping over one it cannot merge — which previously let `#@##ad` split at the `##` those two `#` characters form and merge two exceptions. An exception (`#@#`, `#@?#`) cancels a hiding rule by matching its selector *text*, so folding two of them would leave neither original string in existence and the rules they cancelled would no longer be excepted; `#$#`/`#%#` inject CSS and JavaScript, where `:has-text()` means nothing; and `#?#` is excluded because merging rewrites `:-abp-contains(text)` into `:-abp-contains(/regex/)`, which assumes whatever reads that separator accepts a regex there.
- Deduplicate the alternatives when merging, so a part-merged group does not grow. `/A|B/` plus `A` plus `B` gave `/A|B|A|B/`, and each later run compounded it; splitting is top-level only, so `(a|b)c` stays one alternative.
- Do not merge a nested `:has(span:has-text(x))`. The pattern matches lazily, leaving the base with an unclosed `(` and the argument with an extra `)`, so the rebuilt rule was a bracket short and its regex searched for a literal `)`. Such groups are now left alone.
- Add `--check-rules-on-add` (`.fopconfig`: `check-rules-on-add`) to check newly added lines for rules that cannot work, reported with file and line and prompting before the commit goes ahead. It catches a separator with no selector (`example.com##`), a truncated selector (`##.ad[href="x"`), an option marker with no options (`||example.com$`), an option with no value (`$domain=`) and an unrecognised option (`$thrid-party`). AdGuard HTML-filtering rules (`example.com$$amp-consent`, and the `$@$` exception) are judged as the cosmetic rules they are, split at whichever separator comes first, rather than having their tag read as an option list. An unrecognised option is matched against the known set by edit distance and reported with a suggestion — `unknown option: thrid-party -- did you mean third-party?` — rather than against a table of known misspellings, so a typo nobody has seen before is still named. An option that is simply new gets no suggestion instead of a wrong one. `--remove-bad-rules` deletes the defective lines instead of prompting and then commits what is left, so a run that adds two good rules and one bad one lands the two. Advice — a bare hostname, an unanchored host — is kept and reported, never deleted: it is legal syntax, and in a plain domain-list file it is exactly what belongs there. `--ci` likewise fails only on defects. The checks read the diff against `HEAD`, which is what `commit -a` takes, so a rule already `git add`ed is checked along with unstaged ones. They run before sorting, so they judge — and `--remove-bad-rules` deletes — only lines the author wrote: run after, they saw the sort's merges, and an added `b..com##.ad` beside a committed `a.com##.ad` became `a.com,b..com##.ad`, which was flagged and deleted along with the committed rule. Each line is still judged in the form the sort will write it, so `$redirect_rule=`, `$Third-Party` or `$SCRIPT` — unknown options as typed, repaired by the sort — are fixed rather than deleted. A line that may already hold a committed rule, because the file was sorted since the last commit, is reported and left for a manual fix rather than deleted.
- Flag a bare hostname written as a rule (`domain.com`, `anotherdomain.co.nz`) and suggest `||host^`. It is legal syntax — it matches the name anywhere in a URL — but it also matches `notdomain.com.evil.test` and any URL merely mentioning the name, and it is almost never what was meant. Reported as advice, never deleted by `--remove-bad-rules`: in a plain domain-list file a bare host is exactly what belongs there. Across 608k lines of EasyList and the region lists every instance was in such a file, and no genuine filter list carried one.
- The same pass also flags a malformed domain list (`,example.com##`, `a.com,,b.com##`, `exa..mple.com##`), a selector opening on a combinator (`##> div`), and an empty entry in a `|`-separated option value (`$domain=a.com|`). Balancing covers `{}` as well as `[]` and `()`, so AdGuard CSS injection is checked too.
- Run the same checks in `--ci`: with `--check-rules-on-add`, a CI run audits what the branch added since it forked from the default branch (or the last commit, when HEAD already matches the default branch or none can be found) and exits 1 on a defect. Advice such as a bare hostname is printed as a `Notice:` and does not fail the build. `ignorefiles` is honoured. Without the flag, `--ci` behaves exactly as before.
- Restrict the addition checks to files fop would sort. They ran on every added line in the repository, so a `$` in a shell script or a workflow (`export PATH=$PATH:/usr/bin`, `run: echo "$GITHUB_SHA"`) read as a network rule with an unknown option — deleted by `--remove-bad-rules`, and a CI failure for a pull request that touched no filter list at all.
- Recognise a rule's options with the same pattern the sorter uses, rather than by taking the last `$` and splitting on every comma. `$removeparam=/^utm$/`, `$replace=/(foo)bar/$1baz/` and comma-bearing `jsonprune=`/`xmlprune=` values were all reported as defects.
- Exempt AdGuard JavaScript injection (`#%#`, `#@%#`) and scriptlet bodies from the selector checks: they are not CSS, so an apostrophe in a comment is not an unbalanced quote.
- Add `inline-font`, `beacon`, `mp4`, `noop`, `queryprune`, `strict-first-party`, `strict-third-party` and `webbundle` to the known options, along with AdGuard's DNS modifiers (`dnsrewrite=`, `dnstype=`, `client=`, `ctag=`) and the modifiers that are valid bare on an exception rule, where they switch a whole class off: `@@||site^$urlblock`, `$removeheader`, `$replace`, `$redirect`, `$permissions`, `$urltransform` and their kin. Those bare forms stay unknown on a blocking rule, where they are missing a value. The omission was harmless while an unknown option was only a warning; with the addition checks it deleted valid rules.
- Resolve the CI base from the remote's default branch instead of assuming `origin/master`, and diff from the fork point rather than the branch tip, so a branch that is behind does not see the default branch's deletions as its own additions. With no default branch to find — a shallow PR checkout fetches only the merge ref — the last commit is used; the audit fails only when neither resolves. That includes the default `actions/checkout`, `fetch-depth: 1`, which holds no history to compare with: `--ci` used to pass there having checked nothing, and now fails, naming `fetch-depth: 2` as the fix. On a `main` repository, or a shallow clone missing `HEAD~1`, the diff used to fail silently and the audit passed having checked nothing.
- Preserve CRLF line endings when `--remove-bad-rules` rewrites a file, skip the write entirely when nothing matched, and continue past an unreadable file instead of abandoning the rest.
- Do not abort the commit when every finding is advice: `--remove-bad-rules` had nothing to remove, printed `Removed 0 line(s)` and returned, leaving no way to commit a bare-domain addition.
- Fix both `--ci` audits running `git` in fop's own working directory rather than the repository they were pointed at, so `fop --ci <path>` inspected the wrong tree unless it happened to be launched from inside that repo.
- These checks run only on added lines, never over whole files: with the author present a false positive costs a glance, so they can be stricter than `malformed_rule_reason`, which must only ever match rules that are impossible. Measured at zero false positives over 609k lines of EasyList and the region lists.
- Collapse the unrecognised-option check from a chain of ~29 `starts_with` comparisons to a single hash lookup against a new `KNOWN_OPTION_PREFIXES` set, shared with the new addition checks rather than copied.

## [5.5.0] - 2026-09-13

- Add `--ignore-line-minimum` (`.fopconfig`: `ignore-line-minimum`, also a per-file override) to keep rules shorter than three characters. They are dropped as `malformed rule (too short)` by default, which is right for truncation debris but deletes a short rule an author wrote on purpose. The flag lifts only the length floor: a line starting with `"`, `)`, `]` or `}` is still dropped as debris.
- Move the `#@#` -> `#@?#` exception-separator promotion out of `--abp-convert` and into a new `--adguard-convert` (`.fopconfig`: `adguard-convert`), off by default. `#@?#` is AdGuard's spelling — uBO writes the same rule as plain `#@#` — so emitting it was never part of converting ABP selectors to uBO form, and it fired on rules that had nothing for `--abp-convert` to convert. `--abp-convert` alone no longer rewrites an exception separator; pass `--adguard-convert` (with or without it) to get the old behaviour. The `##` -> `#?#` hiding promotion moves with it, so `--abp-convert` now only renames ABP operators and never rewrites a separator.
- Add `--no-commit-mask` to turn masking off when `.fopconfig` sets a level. `--commit-mask=0` cannot: 0 falls through to level 1 by design, so a config-set level had no command-line off switch.
- Respect `--quiet` (but not `--limited-quiet`, which only suppresses the directory listing) when a pre-commit pull fails. The suggested-fix block was printed unconditionally, so CI logged it on every transient failure.
- Fix the stray-branch recovery advice losing commits. It cherry-picked only `HEAD` and then ran `git branch -D`, so anyone following it with more than one unpushed commit on the branch lost the rest. Now resolves the repository's actual default branch rather than assuming `master`, shows the full commit range, and cherry-picks all of it. The ranges are remote-qualified (`origin/main..<branch>`), since the default branch is read from `refs/remotes/origin/HEAD` and a CI clone may have no local branch of that name — and a stale local one would re-apply already-pushed commits. On the default branch itself — or when no default branch resolves at all, where every suggested range would be `bad revision` — the advice is now just the `--set-upstream` route, instead of a no-op cherry-pick ending in a `git branch -D` that git refuses. The remote is resolved rather than assumed to be `origin`.
- Fix the commit URL for hosts carrying a port or userinfo. `bitbucket.org:443` and `git@bitbucket.org` missed the Bitbucket check and got the singular `/commit/` template, and an `ssh://` remote was printed verbatim (`ssh://git@host/u/r/commits/<sha>`) rather than as a link. The scp form is recognised for any user, not just `git@`, so deploy-key remotes (`deploy@host:u/r`) are linkified too, and `git+ssh://` normalises like `ssh://`. Schemes with no web equivalent (`git://`, `file://`) are left untouched rather than mangled.
- Never print remote credentials. A remote of the form `https://x-access-token:TOKEN@host/u/r`, common in CI, had its token echoed into the `Commit successful:` line. `http://` remotes are covered as well — a self-hosted host on plain http is exactly where an embedded token lives — and userinfo is anchored on the last `@` that is actually followed by a host, so a password containing `@` or `/` no longer leaves a fragment of itself in the printed URL. The same normaliser now backs the `Create PR at:` line, which kept a weaker private copy that passed an https remote through verbatim.
- Treat a URL with userinfo as its host when checking `--commit-mask` exemptions, so `https://git@github.com/...` stays unmasked like every other github.com link.

## [5.4.0] - 2026-09-01

- Add `--commit-mask=N` to defang URLs in commit messages
  - Levels: `1=[.]`, `2=(.)`, `3=space`, `4=preserve subdomain dot (mask only eTLD+1)`, `5=Unicode U+2024 lookalike`
  - Unknown levels fall through to level 1
  - `github.com` and `gitlab.com` (and subdomains) always exempt so PR/issue links stay clickable
  - Compound TLDs handled for ~25 country codes (`co.uk`, `co.nz`, `com.au`, `co.jp`, `com.ng`, `com.hk`, `co.il`, `com.vn`, etc.)
- Add `--commit-mask-users=u1,u2` to restrict masking to specific `git user.name` values
- Add `--commit-mask-bare` to also mask hostnames without `http(s)://` (opt-in; FP risk on filenames)
- Add `--commit-mask-exempt-hosts=h1,h2` for self-hosted Gitea/Forgejo/private GitLab instances. Adds to the built-in `github.com` / `gitlab.com` / `codeberg.org` list.
- Add `--commit-url-template=TMPL` to override the `Commit successful:` URL builder. Placeholders `{base}` and `{sha}`. Default is auto-picked per host: bitbucket.org gets `{base}/commits/{sha}` (plural), everything else gets `{base}/commit/{sha}`.
- Warn at startup if `--commit-url-template` is set but missing `{sha}` (catches typos like `{shA}`).
- Display `Commit message (masked):` label only when masking actually changed the text
- Default `rebase-on-fail` to true; auto-recover from `[remote rejected] cannot lock ref` races between commits
- Add `--no-rebase-on-fail` to opt out of auto-rebase
- Print actionable suggested-fix commands when push fails (rebase conflicts, no upstream branch)
- Stop removing valid three-character rules. The minimum rule length was raised to 4 to catch garbage like `"])`, which also deleted `##a`, `*/*` and `/a/` from list files and reported them as malformed. The floor is back to 3 (counted in characters, so a lone multi-byte character or a stray BOM is still dropped), and lines starting with `"`, `)`, `]` or `}` are rejected instead — no filter syntax begins with a closing bracket or a quote.
- Cap the worker pool at 8 threads (override with `RAYON_NUM_THREADS`). Work is parallelised one file per task, but the pool was sized to the core count regardless of the workload, and each worker holds its own allocator heap. Peak memory on a 32-core machine: 75 -> 27 MB for a single small file, 274 -> 115 MB for 670k lines across 270 files, at equal or better speed.
- Fix `--commit-mask=4` leaking part of the registrable domain when a URL's compound TLD is uppercase. The eTLD lookup was case-sensitive against a lowercase table, so `www.Example.CO.UK` masked only the final dot (`www.Example.CO[.]UK`) instead of the whole eTLD+1 (`www.Example[.]CO[.]UK`).
- Support both spellings of an options-only rule, keeping whichever is written. `*$ping,third-party` was being trimmed to `$ping,third-party`; the `*` is the rule's pattern and the pattern-less form isn't accepted by every consumer of these lists. A bare `$ping,third-party` is still left bare, so existing rules are not rewritten. Applies to `@@*$…` too, and a repeated wildcard (`**$ping`) collapses to one rather than being dropped.
- Fix `$@$` and `#@?#` rules losing selector whitespace. They were missing from the element-rule check, so `example.com$@$script[tag-content="ad config"]` became `"adconfig"` while the identical `$$` form was left alone.
- Fix a rule of nothing but wildcards (`***`) being written back as a blank line.
- Fix silent corruption of AdGuard cosmetic rules. The `$` inside a cosmetic separator was read as the start of a filter-option list, so the `$option.option` typo fix rewrote every `.` in the selector and stylesheet body to `,` — `example.com#$#div.ad { display: none; }` became `div,ad`, which still parses but matches every `div` *or* every `ad` element. Affected `#$#`, `#@$#`, `#$?#`, `#@$?#`, `$$` and `$@$` (not `##`, `#?#` or `#@#`), and `--parse-adguard` avoided it.
- Fix crash on non-ASCII input. A CJK comment header (`! 日本語です`) aborted the run, as did an internationalised (IDN) host in a commit message or git remote.

## [5.3.0] - 2026-03-18

- Add per-file config sections in `.fopconfig` with `[filename]` overrides
- Add `hls=`, `xmlprune=`, `tag=` to recognised filter options
- Add version bump type selector (patch/minor/major) to publish workflow
- Show commit URL and message after successful push
- Overwrite "Connecting to server" and "Comment accepted" lines on success
- Warn when Windows line endings (CRLF) detected, suggest `.gitattributes` fix
- Update GitHub Actions to Node.js 24-compatible versions
- Update README-WIN.md with line endings guide

## [5.2.1] - 2026-03-17

- Add `--benchmark` flag for timing sort performance (3 iterations, reports lines/sec, MB/sec, ms/file)
- Support `--benchmark` with `--check-file` for single file benchmarking
- Fix `jsonprune=` filter parsing: escaped `\$` separator, dot replacement, and space preservation
- Add `mimalloc` allocator for improved parallel allocation performance
- Add PGO (profile-guided optimization) to Linux v3/v4 and macOS ARM CI builds
- Add `parsing.md` documenting filter rule support across ABP, uBO, and AdGuard
- Use `Cow<str>` in `remove_unnecessary_wildcards` to avoid allocation on common path
- Use `Cow<str>` in `filter_tidy` preprocessing to avoid allocation when unchanged
- Fast reject for `is_extended` check in `element_tidy` using match on separator
- Remove duplicate `--add-timestamp=` match arm in CLI parser
- Extract `is_localhost_file`/`is_adguard_file` helpers to reduce duplication

## [5.2.0] - 2026-03-10

- Fix sorting of `-abp-properties` rules

## [5.1.0] - 2026-03-10

- Add `--abp-convert` to convert `-abp-contains`/`-abp-has` into `has-text`/`has`
- Offer v4 AVX optimised builds
- Add security warning information to README
- Suppress intentional clippy `writeln!` warning for Unix line endings

## [5.0.3] - 2026-03-09

- Fix forced Unix line endings (LF) in output files

## [5.0.2] - 2026-02-27

### Features
- Add `--parse-adguard` for improved AdGuard rule parsing (global and per-file)
- Add `--localhost-files=` for specifying specific localhost format files

### Performance
- Replace regex with string ops for localhost sort key extraction and entry validation
- `remove_unnecessary_wildcards` — skip allocation when no wildcards
- `filter_tidy` — avoid allocation when no spaces
- Optimize `add_checksum`: return written checksum, skip redundant verify read
- Avoid mutex lock on every `write_warning` call

### Fixes
- Trim leading/trailing whitespace from element rule selectors
- Adjust typo checks
- Fix clippy warning

## [5.0.1] - 2026-02-10

### Features
- Implement `validate_checksum` functionality
- Add `--validate-checksum-and-fix` option
- Have `--add-checksum` automatically validate the checksum
- Separate datestamp functions into `fop_datestamp.rs`

### Performance
- Avoid redundant String allocations for regex captures in `combine_filters`
- `parse_bool`: trim whitespace and avoid allocation
- `Args::parse`: collect args once instead of iterating `env::args()` multiple times
- Avoid allocating a lowercase copy of the string on every call
- Release mutex locks before file I/O in `flush_warnings`

### Fixes
- Fix regex for combining rules
- Improve `fop_checksum.rs` compatibility

## [5.0.0] - 2026-02-06

### Features
- Add `--add-checksum=<files>` to insert checksums on commit
- Add `--add-timestamp` to update timestamp in file headers
- Add `--git-binary=<path>` for custom git location
- Check for `#+js` for missing `#` typo
- Check for invalid characters in `domain=`

### Performance
- `String` → `Cow<'static, str>` — avoid heap-allocating literals
- `check_additions` — return references instead of cloning
- Replace `LEADING_COMMA` regex with `trim_start_matches`
- `fix_all_typos` — avoid cloning when no typos
- `EXTRA_HASH` — build result from captures instead of running the regex twice
- Implement fast reject for filter processing
- `TRIPLE_DOLLAR` and `DOUBLE_DOLLAR` don't need regex
- Replace O(n) `remove(0)` loop in `remove_unnecessary_wildcards` with single slice
- `format_version_utc` — compute directly instead of format-then-parse

### Fixes
- Remove any excess spaces on network rules
- Prune spaces in domain cosmetics
- Improve banned domains functionality
- Remove dead code, fix `check_additions`
- Improve mutex usage pattern in `write_warning`
- Simplify `flush_warnings` with early returns

## [4.3.2] - 2026-01-27

- Switch from `colored` to `owo-colors` dependency
- Add `--limited-quiet` to suppress directory listing output
- Ensure `A:`/`P:` commit prefixes are followed by a URL
- Include CLAUDE.md project guide
- Refactor `fop_git` for limited git output with `limited_quiet`

## [4.3.1] - 2026-01-21

- Fix `--ci` argument detection
- Allow `--ci` to properly check banned domains in PRs and direct commits
- Support commit comment `--history` from the CLI
- Early return when no history (skip unnecessary loop iteration)

## [4.3.0] - 2026-01-19

### Features
- Add `--ci` mode for GitHub Actions checks (exit codes on failure)
- Implement `rustyline` for better user input with history
- Support `--only-sort-changed` to only process git-changed files
- Add `--rebase-on-fail` to auto-rebase and retry failed pushes

### Performance
- Avoid allocating a new String for every input line
- Pre-allocate HashSet capacity for duplicate detection
- `std::mem::take()` to swap fields without cloning
- Don't hold `WARNING_OUTPUT` lock while writing the file
- Use `std::fmt::Write` and iterate HashSet directly

### Fixes
- Fix a regex parser issue
- Code refactoring with `with_tracked_changes`

## [4.2.9] - 2026-01-18

- Ensure banned-list isn't checked against itself
- Collect duplicates locally, merge once (reduces lock contention)
- Optimize `element_tidy`: collect regex matches before iteration
- Move `SKIP_SCHEMES` to module-level const

## [4.2.8] - 2026-01-17

- Add `--check-banned-list=` to detect banned domains in git additions
- Add `--auto-banned-remove` to auto-remove banned domains and commit
- Ignore additions with `domain=` and `from=` for banned list checks
- Optimize banned domains function

## [4.2.7] - 2026-01-16

- Add `--pr-show-changes` to include rule changes in PR body
- Fix ARM Windows build (avoid VCRUNTIME140 DLL dependency)
- Pre-allocate HashMap capacity for config
- Clear global `SORT_CHANGES` after processing
- Expand typo examples
- Fix ASCII chars and ensure URL is within limit

## [4.2.6] - 2026-01-14

- Allow merging of `:has-text()` on same elements
- Add `--only-sort-changed` to only sort git-changed files
- Allow user to `git restore` on cancelled large commits
- Support `ABORT` to instant revert changes
- Reduce mutex contention in parallel diff collection
- Improve user reporting when a git push fails

## [4.2.5] - 2026-01-10

- Improve git branch name detection with `--create-pr`
- Make `fop_git` work with GitHub, GitLab, and self-hosted git
- Prefer non-master/non-main branches when using `--create-pr`
- Refactor `fop_git.rs` for better remote detection

## [4.2.4] - 2026-01-08

- Add `--ignore-all-but=` to only process specific files
- Add `#[inline]` to hot path functions
- Use `any()` iterator instead of manual loops

## [4.2.3] - 2025-12-31

### Performance
- Optimize localhost sorting with cached key computation
- Optimize element filter sorting with cached key
- Use `to_ascii_lowercase()` for option names
- Use cached `file_type` from walkdir to reduce syscalls
- Optimize typo detection: single regex pass instead of two
- Optimize sort: zero-allocation ASCII case-insensitive comparison

### Fixes
- Fix argument parsing of `--ignore-dot-domains`
- Fix duplicate `base_cmd` args in `create_pull_request`
- Fix line number tracking in diff parser for typo detection
- Handle detached HEAD in branch detection
- Make domain sorting deterministic (non-inverted before inverted)

## [4.2.2] - 2025-12-30

- Sync `package-lock.json` version and add win32 platform

## [4.2.1] - 2025-12-30

- Add `--output` for changed file output
- Allow multiple file output with empty `--output-diff`
- Add Linux RISC-V build
- Improve compatibility for Linux ARM and Windows IA32
- Add Visual Studio Code integration docs

## [4.2.0] - 2025-12-28

- Replace `once_cell` with `LazyLock` (stdlib)
- Remove `dirs` dependency
- Optimize: skip regex parsing for filters without options
- Optimize: avoid double file read using Cursor
- Add `direct-push-users` to bypass PR for trusted users
- Fix Windows ARM building

## [4.1.2] - 2025-12-27

- Create optimized Linux/Windows ARM binaries
- Add domain typo detection (domain separator typos)
- Add `create-pr = true` config option
- Fix typo dry-run bug
- Add warnings for incompatible options
- Fix regex errors in tests

## [4.1.1] - 2025-12-17

- Add `--quiet` to limit verbose output
- Add `--output-diff=` for diff output without modifying files
- Add `--check-file=` for sorting a specific file
- Add `--ignore-config` to skip `.fopconfig`
- Support `--fix-typos` scanning improvements
- Add Windows/Linux ARM builds

## [4.1.0] - 2025-12-15

- Separate git functions into `fop_git.rs` module
- Add `--create-pr` for creating pull request branches
- Add `--fix-typos` for cosmetic rule typo detection
- Use `--rebase` to avoid merge branch commits
- Optimize git commands with `.args()` chaining

## [4.0.4] - 2025-12-13

### Features
- Support ABP `#0` rule parsing
- Support custom `addheader=` flag
- Support additional AdGuard custom rules

### Performance
- Avoid `clone()` in main loop — use `into_owned()`
- Use `&str` comparisons instead of `String` for sorting
- `sort_unstable_by` for 10-20% faster sorting
- Skip combine loop overhead for single-filter sections
- Use AHashMap with pre-allocation for config

## [4.0.3] - 2025-12-12

- Fix Windows npm builds

## [4.0.2] - 2025-12-12

- Validate `--localhost` rules and remove invalid entries
- Refactor into single `process_location` call

## [4.0.1] - 2025-12-12

- Add `--ignore-dot-domains` option
- Add `disable_domain_limit` and `warning_output` support
- Optimize warning output with buffered writes
- Avoid repeated string allocations in domain validation
- Enable Fat LTO optimization
- Target `apple-m1` for macOS ARM builds

## [4.0.0] - 2025-12-11

- Add `--no-large-warning` option
- Add `--file-extensions=` for configurable file extensions
- Add `--comments=` for configurable comment prefixes
- Add missing uBO options

## [3.9.14] - 2025-12-10

- Fix npm publish workflow

## [3.9.13] - 2025-12-10

- Add missing filter flags
- Ensure users get the latest version on install

## [3.9.12] - 2025-12-10

- Add `--ignoredirs=` option ([#1](https://github.com/ryanbr/fop-rs/issues/1))
- Refactor `main.rs` into `fop_sort.rs` and `tests.rs`
- Add `--show-config` option
- Remove EasyList-specific hardcoded rules

## [3.9.11] - 2025-12-09

- Add macOS build support
- Fix npm release issue

## [3.9.9] - 2025-12-09

- Add `--git-message` for non-interactive commit messages
- Add Windows README

## [3.9.8] - 2025-12-09

- Add `--localhost` for hosts file sorting
- Add `--ignorefiles=` option
- Add `.fopconfig` configuration file support
- Add `--config-file=` for custom config path
- Implement `ahash` for faster HashSets
- Use BufWriter for faster file writing
- Add colored terminal output

## [3.9.7] - 2025-12-09

- Add `--disable-ignored` option
- Add `--no-sort` option
- Remove hardcoded `easylist_adservers.txt` reference
- Make FOP.py-compatible sorting the default

## [3.9.6] - 2025-12-08

- Add `--no-msg-check` option
- Add missing selectors
- Build both baseline and optimized x86_64 binaries

## [3.9.5] - 2025-12-08

- Improve support for extended AdGuard and ABP rules
- Fix underscore replacement to only affect option names, not values

## [3.9.4] - 2025-12-07

- Add support for uBO rules
- Improve support for regex, denyallow, removeparam
- Add npm publish workflow

## [3.9.3] - 2025-12-08

- Initial Rust port of Python FOP
- Add parallel file processing with Rayon
- Simplify `remove_unnecessary_wildcards`
- Extract `sort_domains` helper function
- npm package setup
