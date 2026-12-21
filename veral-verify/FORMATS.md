# veral-verify: the formats, byte for byte

Written so that a second reader (another language, another tool) can rebuild each value and get the same bytes. The examples
in the blocks marked `example <name>` are read by `tests/formats.rs`, which checks each against what the code writes: a change
to the code or to an example fails that test. Requirements: `veral-core/specs/toolchain/binder.veral` (R-90, R-91, R-130 to R-132,
R-135 to R-137, R-143). Placeholder words only.

## Before you use it: what `veral` deletes and overwrites

- **`run` deletes the declared result paths of the root** (`results` in the config) before the test command starts. A result path
  that is a folder is deleted with everything in it; one that is a link is removed as a link. They stay deleted when the run turns
  out invalid. Declare as a result only what the test command writes.
- **`verify` overwrites the verdict file that you name**, whatever that file held before. When `verify` refuses (an invalid run or an
  input it cannot read), it removes that file.
- `accept` and `accept-harness` rewrite the lock file and append to the event file. `stubs` rewrites the harness file
  (`main.rs`), keeping what it held and adding lines.
- **The binder does not check who accepts.** It records the name given with `--by`. Keep the lock and event files under the normal
  change review of their repository.
- **Breaking format change from pre-Veral prototype names:** `veral` is a clean break and does not read legacy pre-rename artifacts.
  Old `lang-spec/*` files, `bind.<root>.lock` and `bind.<root>.events` files, `//! lang:` scenario headers, `//! lang-stub:` markers,
  and `lang-bind/1` event lines are no longer recognized (and `veral run`'s result-path guard protects `veral.*.lock` and
  `veral.*.events` only). Upgrading an existing repository requires re-emitting `spec.json` (`veral-spec/1`), renaming `bind.*` lock
  and event files to `veral.*`, updating scenario headers/markers to `//! veral:` / `//! veral-stub:`, and re-accepting scenarios.

## 0. Common rules

- **Hash `h2`:** the text `h2:` and the lowercase hexadecimal SHA-256 (64 digits) of the bytes. The hash of no bytes is
  `h2:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`.
- **Canonical JSON** (the run record, the lock row, the event line, the `implements` record): one line, no white space
  between tokens, the keys of every object in the byte order of their UTF-8 text, the items of an array in the order given.
  A string is written between `"` with `"` as `\"`, `\` as `\\`, the control characters 0x08, 0x0C, 0x0A, 0x0D, 0x09 as `\b`,
  `\f`, `\n`, `\r`, `\t`, any other character below 0x20 as `\u00xx` (lowercase hex), and every other character as itself in
  UTF-8 (`/` and non-ASCII are not escaped). An integer is written in decimal digits. A file of lines ends every line, the last
  one included, with one byte 0x0A.
- **Exit codes:** 0 read or taken (a run that left a record, stubs that were made or kept, an accept that wrote its row, a
  verdict with no finding); 1 only from `verify`: a finding (an orphan or a duplicate in either mode, a hole in the strict
  mode); 2 a refusal, an invalid run or a use that cannot run (R-29, R-30, R-78).

## 1. The tree fingerprint (Term `tree-fingerprint`; R-135 to R-137)

Inputs: the folder of the config (its real path), a root of the config (its `tree`, `ignore` and `results` paths, each relative
to that folder, none absolute and none with `..`) and the record folder (absolute).

1. **Paths.** A declared path is cut into its parts at `/`; an empty part and `.` are dropped (`./src/` is `src`; `.` is no
   part at all, the folder itself). The path of a file is the parts of the tree path it was found under, then the names below
   it, joined by `/`, with no leading `./`. A name that is not valid UTF-8 refuses the read.
2. **What is skipped.** A path is skipped when its parts begin with all the parts of one of: the root's `ignore` paths, its
   `results` paths, the record folder (as a path relative to the config folder, when it lies inside it; a folder outside the
   config folder skips nothing). Skipped means the walk never looks at it. The record folder is skipped whatever the config says.
   Any other folder that changes during a run (a log folder, say) belongs in `ignore`.
3. **What is hashed.** Each tree path is walked, depth first, without following any link:
   - a regular file: its path and `h2` of its bytes;
   - a folder: every entry below it, by the same rules;
   - a symbolic link: its path and `h2` of the text `link:` followed by the target text exactly as the link stores it
     (relative or absolute, not resolved). The link is never followed. A link whose real target (or, for a dangling link, the
     path its text names) lies outside the config folder refuses the read. A tree path that passes through a link whose real
     target lies outside the config folder refuses the read. A link that points inside is allowed in a tree path;
   - anything else (a pipe, a socket, a device): left out, as if it was not there.
   A tree path that is not there refuses the read. A file reached by two tree paths counts once.
4. **The pre-image.** The pairs are sorted by path in the byte order of the path text. For each pair the bytes are: the path
   text, one byte 0x00, the file hash text (`h2:` and 64 hex digits), one byte 0x0A. The pre-image is all the pairs, one after
   the other. With no pair it is empty.
5. **The fingerprint** is `h2` of the pre-image.

Worked example: the folder holds `a.txt` (the byte `x`), `dir/b.txt` (the byte `y`) and a link `l` whose target text is
`a.txt`. The file hashes are `h2:2d711642b726b04401627ca9fbac32f5c8530fb1903cc4db02258717921a4881` (for `x`),
`h2:a1fce4363854ff888cff4b8e7875d600c2682390412a8cf79b37d0b11148b0fa` (for `y`) and
`h2:b3d104dc10291f72a2cc7e02f426b364fec5f654734c594340dc3523f0e89e3b` (for the text `link:a.txt`). With the tree path `.`
the pre-image is (`\0` is the byte 0x00, `\n` the byte 0x0A):

```example fingerprint-pre-image
a.txt\0h2:2d711642b726b04401627ca9fbac32f5c8530fb1903cc4db02258717921a4881\ndir/b.txt\0h2:a1fce4363854ff888cff4b8e7875d600c2682390412a8cf79b37d0b11148b0fa\nl\0h2:b3d104dc10291f72a2cc7e02f426b364fec5f654734c594340dc3523f0e89e3b\n
```

and the fingerprint is:

```example fingerprint
h2:114a36a57424cccbc8e7a74f8c639ed119f9144979b2ef5676c36ef4bd9abd56
```

A tree path that is an empty folder gives the empty pre-image, so the fingerprint is the hash of no bytes (section 0).

## 2. The effective ignore list (R-137)

The list is printed as one line of text beside the verdict and is never written to a file. Its entries, in this order:

1. the root's `ignore` paths, in the order of the config;
2. the root's `results` paths, in the order of the config;
3. the record folder.

Each entry of a path of the config is its parts joined by `/`, and `.` when it has no part. A record folder inside the config
folder is its path relative to that folder (the folder is resolved through links, also where its last parts are not made yet);
a folder outside it is listed as given (absolute). An entry that repeats an earlier entry's text is left out. The line is
`ignore <root id>: ` and the entries joined by `, `. A record folder that is not an absolute path refuses the read. A config
refuses where a result path lies inside the tree and is not ignored (R-136), or an ignore path covers a whole tree path.

```example ignore-line
ignore root-a: target, src/b.txt, target/out.xml, records
```

(the example is for a root with `ignore target` and `ignore src/b.txt`, `results target/out.xml`, and the record folder
`records` inside the config folder.)

## 3. The run record (Term `run-record`; R-91)

One canonical JSON object and a final 0x0A. Fields: `run_id` (text), `tree_fingerprint` (an `h2` value), `exit_code`
(integer), `tests` (array, sorted by `test_id` in byte order, of objects with `test_id` and `outcome` (`pass`, `fail` or `skip`) and,
when present, `skip_reason` and `failure_kind`). No time, host, path or commit id. A reader refuses a record that lacks a
field it reads or holds one of the wrong kind; an unknown `outcome`, `skip_reason` or `failure_kind` is kept.

```example run-record
{"exit_code":101,"run_id":"run-a","tests":[{"outcome":"pass","test_id":"then_1"},{"outcome":"skip","skip_reason":"ignored","test_id":"then_2"}],"tree_fingerprint":"h2:tree"}
```

The record of a run is the file `run.<root id>.<run id>.json` in the record folder (section 8); `run` writes it and never
replaces one.

## 4. The lock row and the lock file (R-90)

The lock file `veral.<root>.lock` has one canonical JSON line for each accepted scenario, sorted by scenario id in this order:
the id is cut into runs of ASCII digits and runs of other characters; two runs of digits compare as numbers (leading zeros
dropped, a shorter number is smaller, equal length by bytes), any other pair of runs by bytes; when every pair is equal the id
with fewer runs comes first, then the plain byte order of the ids. Two rows for one scenario refuse the read. No file is a lock
with no rows. The lock is written whole to a temporary file beside it (flushed to disk) and renamed over the lock.

A row has these fields and no other: `accepted_by`, `harness_hash`, `red_kind`, `requirements` (object, requirement id to its
item hash), `root_hash` (item hash of the `Root` of the config), `scenario`, `scenario_pin` (the first 12 hex digits of the
scenario's item hash), `spec_hash` (item hash of the `Spec`), `terms` (object, term id to its item hash, one hop from the
requirements), `test_file_hash`, `test_ids` (array, sorted in byte order). No run record digest, no per-test red kind, no
commit id, no time.

```example lock-row
{"accepted_by":"role-a","harness_hash":"h2:harness","red_kind":"tdd","requirements":{"R-1":"h2:req"},"root_hash":"h2:root","scenario":"S-1","scenario_pin":"bbbbbbbbbbbb","spec_hash":"h2:spec","terms":{"t-a":"h2:term"},"test_file_hash":"h2:file","test_ids":["then_1","then_2"]}
```

## 5. The acceptance event and the event file (R-142, R-143, R-156)

The event file `veral.<root>.events` is append-only: one canonical JSON line for each acceptance, each ending with 0x0A. An
append opens the file for appending, adds 0x0A first when the file is not empty and does not end in 0x0A (a crash cut the last
line short), writes the line and flushes the file. Nothing already in the file is changed. A reader ignores blank lines and
refuses any line that lacks a field it reads. The accept takes `<lock>.accepting` (a file made new) for its length and removes
it at the end; it appends the event first and then rewrites the lock. The guard holds one line, `pid=<process id> start=<epoch
seconds>`. A guard that exists is refused (`another accept holds ...`) when its process is running or when it does not read as
that line. When its process is gone, the accept clears it under a second guard `<lock>.clearing` (made new, removed after; one
that exists is refused), prints a note and goes on. A last line that is cut short (no 0x0A and not a whole line) is refused by
an append and by a read, with the fix: remove that line by hand (no lock row was written for it). A whole last line that lacks
only its 0x0A is repaired as before.

Fields are those of an evidence log entry: `kind` (one of `check`, `adoption`, `link`, `test_result`, `waiver`),
`key` (the action key, an `h2` value), `subject` (the id the claim is about), `inputs` (object, role to hash) and `claim` (an
object of `property`, `evidence_kind` (one of `authority`, `declared_link`, `executed_examples`, `bounded_check`, `proof`),
`verdict` and `error_side`). Beside them: `root`, `red_kind`, `accepted_by`, `record_digests` (array, in the order given: red then
green), `run_ids` (array: the run id of each of those records, in the same order), `format_minor` (the integer 1: `run_ids` is
the first field added to this format), and, when there is one, `approval` (the reference of the approval, where R-60 applies) and
`red_commit` (the red commit id: here and in no other file). A line whose `run_ids` is not one non-empty string for each entry of
`record_digests`, with at least one, is refused when it is written and when it is read (R-209).
The line leaves out the evidence log's chain fields (`v`, `run`, `seq`, `prev`, `id`, `signer`, `sig`, `links`, `mode`, `ts`): the
log adds them when it ingests the line. A writer refuses an unknown `kind`, `evidence_kind` or `red_kind`, and an empty `key`,
`subject`, `property`, `verdict` or `error_side`; a reader keeps an unknown `kind` or `evidence_kind`.

An acceptance holds these fixed values (open choices of stage D1; the field names are fixed, the values are not): `kind` `test_result`, `evidence_kind` `executed_examples`, `property` `tests-bound-to-scenario`,
`verdict` `pass`, `error_side` `false-green`.

The `inputs` of an acceptance have exactly these nine roles, each an `h2` value: `harness` (the harness hash), `requirements` (the
hash of the canonical JSON of the row's `requirements` object), `root` (the `Root` item hash), `scenario` (the Scenario's whole item
hash; the row holds only its pin), `spec` (the `Spec` item hash), `terms` (the hash of the canonical JSON of the row's `terms`
object), `test_file` (the hash of the scenario file's bytes), `test_ids` (the hash of the canonical JSON array of the sorted test
ids) and `tree` (the tree fingerprint of the green record). The `key` is the hash of the canonical JSON of
`{"hash_scheme":"h2","inputs":<the inputs>,"tool":"veral/1"}`. `record_digests` are the hashes of the bytes of the red record
(for red kind `tdd` only) and then of the green record.

```example acceptance-values
kind test_result
evidence_kind executed_examples
property tests-bound-to-scenario
verdict pass
error_side false-green
tool veral/1
```

```example event-line
{"accepted_by":"role-a","claim":{"error_side":"Placeholder side","evidence_kind":"executed_examples","property":"Placeholder property","verdict":"pass"},"format_minor":1,"inputs":{"scenario":"h2:s","test_file":"h2:f"},"key":"h2:key","kind":"test_result","record_digests":["h2:red","h2:green"],"red_commit":"commit-a","red_kind":"tdd","root":"root-a","run_ids":["run-red","run-green"],"subject":"S-1"}
```

## 6. The approval record (R-131, R-132)

A JSON object with four fields, each a non-empty string: `of` (the Requirement id), `pin` (the pin as approved), `by` (a Person
id) and `at` (the time, as written). A reader refuses a record that lacks one or holds it empty or of another kind; other
fields are ignored. The binder reads it and never writes it (who writes it is not a binder requirement). It is never a field of
a Requirement.

```example approval
{"of":"R-1","pin":"aaaaaaaaaaaa","by":"person-a","at":"Placeholder time"}
```

## 7. The `implements` record (R-130)

A canonical JSON object and a final 0x0A: `function` (text), `of` (a Requirement id) and `root` (a root id), each a non-empty
string. Nothing reads it before slice 8.

```example implements
{"function":"module::function_a","of":"R-1","root":"root-a"}
```

## 8. `stubs`, `run`, the Rust adapter and the red line (stage C)

Requirements: R-36, R-37 to R-45, R-48, R-64, R-70 to R-72, R-79, R-82, R-87, R-88, R-93, R-121, R-149.

**The run id.** `run` takes it from `--run-id <id>`; without that option it makes one, `<nanoseconds since 1970>-<process id>`.
A build system can pass its own.

**The run record file.** `run.<root id>.<run id>.json` in the record folder. The root id and the run id are each 1 to 128
characters of `A-Z a-z 0-9 . _ -`, and neither is `.` or `..`; anything else refuses the run before the command starts. The file
is made new (a temporary file beside it, flushed, then linked to the name): a record that is there is never replaced, and a
second run of one id on one root is refused before its command starts. The record folder is made when it is not there. An
invalid run writes no record.

**What makes a run invalid** (exit 2, standard error `invalid run: <reason>`): the tree fingerprint at the end differs from the
one at the start (R-42); a result path is missing after the run, is not a regular file, or is a folder with no `.xml` file in it
(R-43, R-65); a result file is not well formed; the run holds no claimed test (R-44); the command exited non-zero while no test
failed (R-93). A test that failed without being claimed is no reason:
the run is judged by the claimed tests and the unclaimed failures are printed (R-45). A result path that is a link is removed
before the command starts and never followed; a result path that covers a tree path (or is a part of one) refuses the run before
anything is deleted (R-38). So does a result path that is `.git` or inside it, that is or holds the record folder or the config
file, or that is or holds a `veral.*.lock` or `veral.*.events` file, whatever the letter case of the name (which is how `run`, not
told the lock folder, knows one). Known limit: a lock folder that holds no lock or event file yet is not recognised, so a result
path that is or holds it is deleted.

**The scenario token and the files (Rust).** The token of a scenario id is the id in lowercase with `-` and `_` written as `_`;
an id that holds any other character than `A-Z a-z 0-9 - _`, or starts with other than a letter, or two ids with one token, refuse
`stubs` before anything is written. The scenario file is `<scenario folder>/<token>.rs`; its first line is the header
`//! veral: <spec id>:<scenario id>`. The harness file is `<scenario folder>/main.rs`; its line for a scenario is `mod <token>;`.
A file claims a scenario only when its name is the token of a scenario of the spec and its first line is that header (R-1).

```example rust-harness-line
mod s_1;
```

**The stub (R-70, R-71, R-82, R-87, R-88, R-149).** For each scenario of the spec with nothing at the path of its scenario file
(not a file, not a link, not a folder), in the order of the spec. Every test is named `then_<n>` for the number (from 1) of its
`then` line, in both modes. A scenario with no `then` line, or a copied text with a line break in it, refuses `stubs` before
anything is written. The stubs are written after the harness file: `main.rs` is written whole (a temporary file and a rename,
keeping what it held, adding a line `mod <token>;` for each scenario that has none, and a final newline), then each stub is
made new. A stop between the two leaves a harness line without a file (a loud compile failure), and the next `stubs` writes the
file and adds no second line. With `stubs ids` the stub copies the ids and no line of the scenario:

```example stub-ids
//! veral: spec-a:S-1
//! veral-stub: remove this line when the tests are written.
//! verifies R-1
//! verifies R-2

#[test]
fn then_1() {
    panic!("stub: then_1 of S-1 is not written");
}

#[test]
fn then_2() {
    panic!("stub: then_2 of S-1 is not written");
}
```

With `stubs lines` the lines follow the `verifies` lines, one `//! given <text>`, `//! when  <text>` (two spaces) and
`//! then  <text>` (two spaces) for each line, in the order of the spec:

```example stub-lines
//! veral: spec-a:S-1
//! veral-stub: remove this line when the tests are written.
//! verifies R-1
//! given Placeholder line A
//! when  Placeholder line B
//! then  Placeholder line C

#[test]
fn then_1() {
    panic!("stub: then_1 of S-1 is not written");
}
```

The stub marker line is this line, alone on its line (trailing blanks do not hide it); a scenario file that holds it is a stub
(R-82):

```example stub-marker
//! veral-stub: remove this line when the tests are written.
```

**The test id (Rust).** The binary id that nextest reports as `classname`, one space, and the test name that it reports as `name`.
The scenario token of a test is the first segment of the name (the text before the first `::`); a name with no `::` has none.

```example rust-test-id
crate-a::scenarios s_1::then_1
```

**The Rust result file.** The adapter reads the JUnit XML of cargo-nextest, tolerantly: it takes each `testcase` element,
whatever the other elements and attributes are. The tests of a run are sorted by test id in byte order before they are recorded
(section 3): the order of the file is the order in which the tests finished, which changes from run to run (R-39). A `skipped`
element is a skip with the reason `ignored`; a `failure` or an `error` element is a failure; any other test is a pass. A test
that is `#[ignore]`d is not in the file at all (see below), so it is no claimed test and never a pass. The failure kind is
decided by the text of the `failure` element (or `error`) alone, see "The layout of a failing testcase". A result path that is a
folder is read as every file in it that ends in `.xml`, in the byte order of the names. An element `flakyFailure`, `flakyError`,
`rerunFailure` or `rerunError` refuses the file: the profile of section 9 never retries (R-20). A file nested more than 64 levels
deep, with a tag that is not closed, or without a `name` or a `classname` on a `testcase` is refused.

**The layout of a failing testcase (R-64, R-65; OBSERVED).** Seen in a real run of the profile `scenarios` of section 9 on the
crate `veral-verify/tests/fixtures/nextest-red` (11 tests: one passing, nine failing in different ways and one `#[ignore]`d), with
the command `cargo nextest run --manifest-path <fixture>/Cargo.toml --profile scenarios --no-fail-fast` on
2026-12-04, with cargo-nextest 0.9.152 (`cargo nextest --version`, aarch64-apple-darwin). The file nextest wrote is
kept as `veral-verify/tests/fixtures/nextest-red/junit-observed.xml`, and the tests of `tests/adapter.rs` read it. What it shows:

- A testcase is `<testcase name="<module path>::<test>" classname="<crate>::<binary>">`, the binary id being `nextest-red::scenarios`
  for the integration test binary `scenarios`. A passing testcase has no child element.
- A failing testcase holds a `failure` element with `message` and `type="test failure with exit code 101"`. The text of that
  element is the panic that failed the test: the header line `thread '<name>' (<thread id>) panicked at <file>:<line>:<column>:`
  (the `message` attribute holds the same header without the final colon), then the message of the panic, then the line
  `note: run with ...RUST_BACKTRACE...`. The file is relative to the crate (`tests/scenarios/cases.rs`).
- `system-err` holds every panic of the test, including the ones the test caught, and `system-out` holds libtest's own lines.
  When a test caught a panic and then failed by another, the `failure` text holds only the panic that failed the test: a caught
  assertion then a stub panic reads as the stub panic (`failure` text), though `system-err` holds both.
- The message of `assert_eq!(a, b)` is ``assertion `left == right` failed`` then the lines `  left: <a>` and ` right: <b>`
  (``assert_ne!`` has `!=`; with a text, ``assertion `left == right` failed: <text>``). The message of `assert!(cond)` is
  `assertion failed: <expression>`. The message of `assert!(cond, "text")` is `text` alone, the same as `panic!("text")`.
- An `#[ignore]`d test is not in the file: the 11 tests gave `tests="10" skipped="0"`. (The reader still reads a `skipped`
  element as a skip, for a runner or a mode that writes one.)

The failure kind follows from that. It is `assert` when the first line of the `failure` text that starts with `thread '` and holds
` panicked at ` is followed by a message of one of the two assertion signatures above, and the file in its location is
`<scenario folder>/<token>.rs` directly, for the token that starts the test name (a folder in front of the scenario folder is
allowed; another file, a file in a folder below or a test with no `::` in its name is not). The first such header decides, the
later ones do not. Every other failure is `other`: a stub panic, `unwrap`, a failure with no panic text of its own (a timeout, an
abort or an exec failure: none of these was run, so their layout is UNVERIFIED and they are `other` by this rule), and a panic the test wrote by hand (R-64). Limits: `assert!(cond, "text")` is `other`, because its text
is not told from a `panic!`; `panic!("assertion failed: <x>")` written in the test's own file is read as `assert` (a message in
the exact signature cannot be told from the real one), and so is a hand-written message with the `assert_eq!` signature and its
`left` and `right` lines. Only running the red commit's tests again catches those (section 10). No compile failure was run: with no result
file written the run is invalid (R-65, section 8 above).

**The red line (R-36, R-79, R-121).** Printed on a requirement's verdict line: `red: ` and the red kinds with the number of the
requirement's scenarios of each, in the order `tdd`, `demo`, `none` (always shown), then `mutant` when its count is not 0, then any
other kind by name; each as `<kind> <count>` and separated by `, `. The word `red` is the only name for them; `evidence_kind` is the
name of the five evidence kinds, and a red kind in its place is refused. A scenario has one red kind: an accept names exactly one of
`tdd`, `demo`, `none`; `mutant` is not built before slice 5 and is refused.

```example red-line
red: tdd 2, demo 1, none 1
```

## 9. The nextest profile `scenarios` (R-20)

The repository's `.config/nextest.toml` holds the profile that a Rust root runs under. It never retries and writes the JUnit file
to `target/nextest/scenarios/junit.xml`, which a root declares in its `results` (inside `target`, which it ignores).

```example nextest-profile
[profile.scenarios]
retries = 0

[profile.scenarios.junit]
path = "junit.xml"
```

## 10. `accept`, `red check` and `verify` (stage D1)

**Who accepts (R-126).** `accept` and `accept-harness` need `--by <name>`, which is recorded as `accepted_by` in the row and the
event. A name that is empty or holds only white space is refused. The binder checks nothing else about it.

**`accept` (R-5, R-7, R-60, R-79, R-82, R-99, R-117, R-124, R-150).** The order of the checks: the name; the form of the approval
reference; the config, the root and the spec; a scenario file that claims the scenario and holds no stub marker; the lock folder
is there; the green record (of the tree now, a valid run, and every test of the scenario passed); under `stubs ids` the test names
(below); the red kind and the red run; the approval of a changed requirement; then the write.
Nothing is written before the last check. The red kind is one of `tdd`, `demo`, `none`. `tdd` needs a red record and a red commit,
and the red run must pass `check_red`; `demo` and `none` take neither. `tdd` also needs `--repo <folder>`, the repository that
holds the red commit: the scenario file at the red commit must have the hash that the file has now, or the accept is refused
(R-63, R-67: a scenario file that changed after its red run, or is not in the red commit, does not get `tdd`). The commit is
written to the event and handed only to git (R-124). `accept` makes a new folder `veral-red-<process id>-<number>` in the
system's temporary folder (a folder or file already at that name refuses the accept and is left as it is), makes a detached
worktree of the red commit inside it, takes its tree fingerprint with the root's declaration and ignore rules (the folder of the
config is the same path below the worktree, and a record folder inside it is mapped the same way), and removes that folder, and
nothing else, on every path, with a guard that runs on a panic too. Git is told to forget that worktree only; `git worktree
prune` is never run. An accept that is interrupted (killed, or stopped with Ctrl-C) can leave that folder and its worktree
behind; `git worktree remove --force <path>`, with the path that `git worktree list` shows, removes both the worktree and git's
record of it, and the empty folder around it can then be deleted. The red record's tree fingerprint must equal the fingerprint taken, or the accept is refused naming the
commit and both fingerprints (R-124). Failing to make the worktree or to take the fingerprint refuses.

**Git.** The binder runs the first `git` found on `PATH`, looked for once. Relative and empty entries of `PATH` are skipped;
with no `git` found, the accept is refused. Git runs with the hooks of the repository
off, without the system configuration, and without the `GIT_` variables that change where it looks or what it reads.

The row's `requirements` and `terms` are the item hashes of the requirements the scenario `verifies` and of the Terms those
requirements name in `system` and `uses` (one hop; a name that is not a Term of the spec is refused). A requirement hash that
differs from the existing row's, or a waiver in a requirement of a scenario that has no row yet, needs `--approval <reference>`
(R-60; the reference is one word and not empty); it goes to the event. This check reads the lock under the guard of the write.
`accept-harness` writes every row under one guard and in one write of the lock.

**Test names under `stubs ids` (R-150).** The tests of a scenario with `n` `then` lines are named exactly `then_1` to
`then_<n>` (the name after the scenario token and `::`; decimal, no leading zero): no other name, none missing. Under `stubs
lines` the names are the author's.

**The harness hash (R-53, R-140).** The hash of the sorted pairs `<path>` 0x00 `<file hash>` 0x0A over the root's declared `harness`
paths (the bytes of section 1, over these paths instead of the tree), leaving out the scenario files `<scenarios>/<file name of the
token>` of every scenario of the spec. The config file is not hashed in: the row's `root_hash` and `spec_hash` cover it. A file in
the scenario folder that is no scenario file of the spec (an orphan, a helper) is in the harness hash.

**`accept-harness` (R-97, R-141).** For one root, after a change of the harness, the config or the spec item hashes: the caller
gives a green record of the new state. Every row of the root is checked first (its scenario file, pin, requirement and Term
hashes are the row's, and the green record holds exactly the row's test ids, each passed); when one is not, the command names the
scenario and writes nothing. Then each row is rewritten with the new `harness_hash`, `root_hash` and `spec_hash`, and one event is
appended for each.

**`red check` (R-75, R-122 to R-125).** `red check <config> <root> <spec.json> <scenario> <red record> <green record>` requires
the same claimed ids in both records and each failed with kind `assert` in the red one; a failure of kind `other` is refused with
"assert without a message, or with assert_eq!/assert_ne!".

**`verify` (L1a, L1b).** One line for each requirement, one for each pair of scenario and root, one for each orphan and duplicate and
one for the counts. A hole has these reasons, listed in this fixed order, the first standing for the hole: `no-file` (no scenario
file claims the scenario; it is the only reason), `unaccepted` (no row, or a row that its latest acceptance event does not back:
the event's `test_file`, `harness`, `root`, `spec`, `requirements`, `terms` and `test_ids` inputs, its `scenario` input's pin,
its red kind and its `accepted_by` must be the row's), `stub`, `stale-scenario` (the pin), `stale-requirement` (any requirement hash
or Term hash differs from the row's; a changed `why` or a Term the scenario's requirements do not name is no change),
`judge-changed` (the file hash differs, or a test under the scenario's segment is not in the row), `harness-changed` (the
harness hash, `root_hash` or `spec_hash`), `failing`, `skipped`, `not-run` (a test id of the row that some record of the tree now
lacks), `undecided` (records of the tree now that disagree on a test id), `unproven` (origin `new` with red kind `none`). Only
records whose fingerprint is the tree now are read; each must be a valid run (a claimed test, and exit 0 or a failed test), or
the command is a refusal (exit 2). A pair is `waived` when its row is backed and its requirement
hashes are current and every approved requirement it verifies has a `waiver`. A scenario whose requirements are all not
approved is not counted (`draft`). Orphans: `header-mismatch`, `unknown-scenario` (the subject is the file's token), `lock-row-without-file`
(the scenario id), `stray-segment` (a test segment of a scenario of the spec that has no file). Duplicates: `two-files` (the
scenario id), `test-id-twice` (the test id). Exit 1 for any orphan or duplicate; in the strict mode also for a hole that is counted.

The verdict file holds only ids, hashes, state names and counts, one canonical JSON line each, in this order: the requirements
(natural id order), the pairs (the roots in the order of the config, the scenarios in natural id order), the orphans, the
duplicates, and the counts. It is the same in both modes (R-26), and the ignore list is printed beside it, never in it (R-137).

```example verdict-lines
{"counts":{"bound":1,"hole":0,"waived":0},"kind":"requirement","red":{"demo":0,"none":1,"tdd":0},"requirement":"R-1","status":"approved"}
{"gating":true,"kind":"pair","reasons":[],"red_kind":"none","root":"root-a","scenario":"S-1","state":"bound"}
{"bound":1,"draft":0,"duplicate":0,"hole":0,"kind":"counts","orphan":0,"waived":0}
```

**The playbook line, and its limit (R-64).** A scenario test asserts with `assert_eq!`, `assert_ne!` or `assert!` without a
message. Libtest prints the text of such an assertion in fixed shapes, which is how the adapter tells an assertion from another
panic. The limit: a hand-written `panic!` that carries libtest's exact assertion text reads as `assert`, and `assert!(cond, "text")`
prints only its text, so the adapter reads it as a panic of another kind (refused as a red). Only running the red commit's tests
again, in a worktree of your own, catches a forged assertion; the binder does not run them.
