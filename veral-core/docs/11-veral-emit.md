# 11. `veral emit`, `veral lint` and `check --format json`

These three give other tools what `veral check` and `veral show` give a person. The `.veral` files stay the only truth: nothing here
is a second copy to keep up to date. The tests are `veral-core/tests/toolchain.rs`; the language side is [SPEC.md](../SPEC.md) sections 12
to 14. The choices that are open are O20 to O29 in its section 8.

| Command | Exit 0 | Exit 1 | Exit 2 |
|---|---|---|---|
| `veral emit` | The file is written, and the command prints `wrote <path>: <N> items`. | A check failed: the faults as `veral check` prints them, nothing written, an older veral-spec file at `--out` removed. | The command cannot run: bad arguments, an unreadable file, a data file outside the working folder, `--spec` missing or bad, `--out` missing or naming anything but a veral-spec file. |
| `veral lint` | No finding. | A finding, or the faults of `veral check`, or no requirement to look at. | As `veral check`, or a schema without the shape `veral show` reads. |
| `veral check --format json` | One object, `ok` true. | One object with the faults, `ok` false. | As `veral check`: the message is on standard error, not JSON. |

## `veral emit`: the compiled form

```shell
veral emit examples/schema.veral examples/people.veral examples/outcomes.veral examples/password-reset.veral --out spec.json --spec password-reset
```

`veral emit` runs every check first. When one fails it prints the faults as `veral check` does, exits with 1, writes nothing, and
removes an older emit already at `--out` (before it refuses anything else, even a bad argument), so that an older `spec.json` is
never read as the current one. It removes or replaces only a veral-spec file, that is JSON whose `format` starts `veral-spec/`: when
`--out` names a directory, an input or any other file, it exits with 2 and leaves that file alone. The file is written whole, by a
temporary file and a rename. `--out` is always required:
there is no default path. `--spec <name>` is required when the schema has a class `Requirement`; the name is one word, with no
space and no `:`, and it is not `_`, which stands for no spec. Every data file must be inside the folder where you run the command, because the output names each file relative
to it. The output is a build artifact: do not commit it.

The output is one JSON object. Its keys are sorted, it is indented with two spaces, and it ends with one newline, so two runs on
the same files give the same bytes. It starts like this (the golden file `tests/fixtures/emit/password-reset.spec.json` is the whole
of it):

```output tests/fixtures/emit/password-reset.spec.json
  "format": "veral-spec/1",
  "hash_scheme": "h2",
```

- **`items`**: one object for each block, in the schema's class order and then by id with numbers compared as numbers (`R-2` before
  `R-10`). Each has `class`, `id`, `qid` (`<spec>:<class>:<id>`), `hash`, `fields` (`[name, value]` pairs in the order written) and
  `derived` (what the tool works out: the sentence of `veral show` and its word count, the priority, the scenarios that verify it).
- **The rank block** is an item of the class `rank` whose id is the ranked class. It has one `[tier, id]` pair for each id:

```output tests/fixtures/emit/password-reset.spec.json
      "fields": [
        [
          "1",
          "O-1"
        ],
        [
          "2",
          "O-2"
        ]
      ],
```

- **The top-level keys** besides these: `format`, `hash_scheme` and `produced_by` (the tool and its version, information only),
  `spec` (the `--spec` name, or `null`), and the two hashes `schema_hash` and `digest` (below).
- **`links`**: one entry for each reference value, `{type, from, to}`.
- **`checked`** and **`not_checked`**: the same words the pass message prints, so no reader shows a pass as more than it is.
- **`map`**: where each item is. `sources` lists the data files with the hash of their bytes; `at` gives the line of each item and of
  each of its field lines. It is the only part that moves when a block moves.

The output never holds a timestamp, an absolute path, a host or user name, a commit id, a test result or a comment.

### The hashes

Every hash is `h2:` and the SHA-256 of bytes this tool builds itself, never of the JSON text. The **item hash** covers the class,
the id and the fields that are not marked `unhashed` in the schema (chapter 6), with the fields in the order the class declares
them. The values of a reference field (`uses`) are sorted, so their order in the file means nothing; the lines of a text field
(`then`) keep the order written. In a rank item the ids of one tier are sorted. In `examples/schema.veral`, `title`, `owner`,
`status`, `approved_by` and `approved_at` are marked, so they are in `fields` and not in the hash. The **digest** covers the schema
hash and every item hash. The **schema hash** covers the schema's lines without whole-line comments and blank lines (SPEC.md 12.2,
O23), so marking or unmarking a field, or swapping two field declarations, moves it and every hash that follows. The **pin** of an item is the first 12 hex digits of its hash; nothing prints it yet. A reader of the
output gates only on `format` and `hash_scheme`; `produced_by` is information only.

What moves what:

- Adding comments or blank lines, reordering blocks, re-wrapping a continued value, and moving a block to another file move only
  `map`. No item hash moves and the digest does not move.
- Reordering the field lines inside one block moves the order of that item's `fields`, its lines in `map` and the bytes of its file.
  No hash moves, because the hash reads the fields in the schema's order.
- Changing a field marked `unhashed` moves no hash and not the digest. Changing one value of any other field moves that item's
  hash and the digest, nothing else.
- Swapping two `uses` lines moves no hash; swapping two `then` lines moves that item's hash.
- Moving an outcome to another tier moves the rank item's hash and the digest.

## `veral lint`

```shell
veral lint examples/schema.veral examples/people.veral examples/outcomes.veral examples/password-reset.veral
```

This example exits 1 with six findings. Five approved requirements lack a `source` line and R-3 has 26 words.

`veral lint` checks the approved requirements (all of them with `--all`) for what a tool can check: the derived sentence has at most
25 words, it holds none of `should`, `may`, `etc.`, `properly` and `as needed` as whole words, the obligation is `shall`, and the
requirement has a `source` line. It prints one line for each finding and a count, and exits with 1 when there is a finding.
The smaller `nosource.veral` fixture gives this output.

```text
nosource.veral:1: R-5: there is no source line. Add one that says where the requirement comes from.
1 finding in 1 requirement.
```

With `--all`, drafts are linted too. The same fixture, `tests/fixtures/lint/nosource.veral`, with `--all` (as pinned in
`veral-core/tests/toolchain.rs`):

```text
nosource.veral:1: R-5: there is no source line. Add one that says where the requirement comes from.
nosource.veral:8: R-6: the sentence uses "may", which is banned. Say it in exact words instead.
nosource.veral:8: R-6: the obligation is "may", not "shall". Change it to shall.
nosource.veral:8: R-6: there is no source line. Add one that says where the requirement comes from.
4 findings in 2 requirements.
```

When the schema has a class `Outcome` with a `standing` field and `Requirement` has a `serves` field, `veral lint` also looks at
every adopted outcome (with or without `--all`) and reports one that no requirement, of any status, names in `serves`. The line
points at the outcome's header, and the count line then ends `and <N> adopted outcomes`:

```text
outcome_unserved.veral:3: O-2: the outcome is adopted, but no requirement serves it. Add a `serves` line for it to a requirement, or change its standing.
1 finding in 1 requirement and 2 adopted outcomes.
```

A sentence over the limit reads `long.veral:1: R-2: the sentence has 28 words; the most is 25. Shorten it or split it into two
requirements.` A clean file prints only `0 findings in 1 requirement.` and exits with 0. Words are matched whole and without regard
to case, so `mayor` and `shoulder` are not findings.

Two cases are not a pass. When there is no requirement to lint (without `--all`, only approved ones count) and no adopted outcome
either, it prints on standard
error `veral: no Requirement to lint in the data files (without --all only approved requirements are linted); a lint of nothing is
not a pass.` and exits with 1. When the files have faults, it prints them as `veral check` does and exits with 1. A schema without
the classes `veral show` reads exits with 2 (chapter 9, "Messages of `veral show`", with `lint` in place of `show`).

**Active voice, present tense and one thing in each sentence stay a human review.** The lint cannot judge them.

## `veral check --format json`

```sh tests/fixtures
veral check schema.veral good.veral --format json
```

With `--format json` the faults come as one object on standard output, and standard error is empty. The exit codes do not change.
`ok` is true when there are no faults. A pass is this object (the value pinned in `veral-core/tests/toolchain.rs`; the keys are sorted):

```text
{
  "faults": [],
  "format": "veral-check/1",
  "ok": true
}
```

Each fault has `code` (the kind name, such as `unknown-field`), `file`, `line`, `column` and
`message`:

```text
{
  "faults": [
    { "code": "unknown-field", "column": 5, "file": "unknown_field.veral", "line": 3, "message": "..." }
  ],
  "format": "veral-check/1",
  "ok": false
}
```

The `message` is the plain sentence of the text output, then its notes, one to a line; it is shortened to `...` above. `code` is
one of nine names: `unknown-field`, `unknown-term`, `bad-id`, `rule-failed`, `unknown-value`, `missing-field`, `repeated-field`,
`unknown-class` and `syntax`. `--format` belongs to `check` only; `text` is the default.

## Mistakes in the command line

All exit with 2. The words are from `veral-core/src/command.rs`.

| You wrote | It prints |
|---|---|
| `--format xml` | ``veral: --format is text or json, not `xml` `` |
| `--format`, `--out` or `--spec` with no value | `veral: --out needs a value`, then the usage |
| an option twice | `veral: --out is given twice` |
| an option the command does not have | ``veral: `--all` is not an option of this command``, then the usage |
| `emit` without `--out` | `veral: veral emit needs --out <path>; there is no default path, so no older file can be read as current.` |
| `emit` without `--spec`, with a `Requirement` class | ``veral: this schema has a class Requirement, so `veral emit` needs --spec <name>.`` |
| `--spec _` | ``veral: --spec `_` is the name that stands for no spec in a qualified id; choose another name.`` |
| `--spec "a b"` or `a:b` | ``veral: --spec `a b` is not one word; a spec name has no space and no `:`.`` |
| a data file outside the folder | ``veral: `<path>` is outside the working folder; emit records file names relative to it. Run veral from a folder that holds the data files.`` |
| `--out` naming an input | ``veral: `<path>` is an input file; --out names the file to write, so it is not removed.`` |
| `--out` naming any other file | ``veral: `<path>` is not a veral-spec file, so --out will not replace it. Name another file, or remove this one yourself.`` |
