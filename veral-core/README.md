# Veral (veral-core)

**`veral` is a checker for requirements.** You write down what a system must do in plain text files. `veral` reads them and finds the
slips that a tired reviewer skims past. The guide is written for engineers with strong product management instincts, who have
never seen it. An engineer who writes or owns the requirements for a tool or a feature checks them with `veral`
before building.

You need Rust (with its build tool, cargo) and git installed before you start; both are prerequisites for this guide.

## Before and after

**Before.** In a document, requirement R-5 is one sentence: "If a reset link is used a second time, then the reset service shall
refuse the second use and leave the account unchanged." Mistype a name in it ("the reset servce"), or mark it approved with no test
behind it, and nothing in a document objects.

**After.** The same requirement is written in `veral` as the `Requirement R-5` block under "What you write" below, with scenario S-2
verifying it. `veral check` reads every such block. The guide's test file for mistakes, `docs/errors/data-faults.veral`, has a
requirement that names `servce` and 19 other faults, put there on purpose. Run this from the `veral-core` folder (`base.veral` holds the
names that the faulty file refers to):

```shell
veral check examples/schema.veral docs/errors/base.veral docs/errors/data-faults.veral
```

It prints `20 problems in 1 file.` and exits with 1. Step 6 below shows the `servce` one.

## Before and after, on a larger spec

`specs/toolchain/binder.veral` holds the requirements of the verification/binding engine (implemented in `veral-verify` and
exposed through the unified `veral` CLI); a requirement file like it sits beside the code, in the repository, as any other source file does. Here is one of
its requirements.

**Before.** In a document it is one sentence: "If the header of a scenario file disagrees with its path, the binder shall report an
orphan." A typo in "binder", or an approval with no scenario behind it, passes unseen.

**After.** The same requirement in `veral` (excerpt of `specs/toolchain/binder.veral`, lines 379 to 391):

```veral specs/toolchain/binder.veral
Requirement R-3
    title      A header must match its path
    pattern    unwanted
    system     binder
    obligation shall
    if         the header of a scenario file disagrees with its path
    response   report an orphan.
    status     draft
    uses       binder
    uses       orphan
    uses       header
    serves     O-1
    source     the binder design
```

What `veral` would catch in the plain sentence's version of this block, by rules this guide describes:
- a misspelt `system` or `uses` name is an `unknown-term` fault, as in step 6 below;
- once its status is `approved`, a scenario that `verifies R-3` (here S-2, in the same file) or a waiver is required;
- an approved requirement may serve only an adopted outcome, so `O-1` must be adopted, as it is in `examples/outcomes.veral` ([chapter 3](docs/03-outcomes-and-whys.md)).

`tests/toolchain.rs` (the test `the_toolchain_specs_emit_and_lint_runs_on_them`) runs `veral emit` and `veral lint --all` on this
file, and `veral emit` runs every check first. I quote no result of that run here.

## Use it right now

Two commands put `veral` on your machine and take you to the folder the rest of this guide works from, starting at the root of
your checkout of this repository:

```shell
cargo install --locked --path .
cd veral-core
```

Every command in this guide runs from that one `veral-core` folder. You need git, and Rust with cargo ([rustup](https://rustup.rs)
installs both Rust and cargo). There is no ready-made program to download; you build it from the source, which takes a few
minutes the first time. To check Rust first, run `rustc --version`; it should print 1.99 or newer. These commands do what steps 1 to 3 of ["Try it in five minutes"](#try-it-in-five-minutes) describe,
so you can start at step 4.

## Who it is for

Engineers with strong product management instincts, who write down what something should do and want the list to hold together.
If your requirements live in a long document that a person has to proofread, this is for you.

## The problems it solves

A long list of requirements goes wrong in quiet ways. `veral` looks for these:

- **A name that does not exist.** A requirement says "the reset servce", and nobody notices the typo. `veral` points at it and
  suggests the name you probably meant.
- **An approved requirement without a scenario or waiver.** It is marked approved, but has no scenario that verifies it and no stated
  reason why not. `veral` finds it.
- **A goal that nobody has claimed.** A requirement serves an outcome that no named person has adopted, or an outcome is adopted
  but nothing serves it. `veral check` finds the first and `veral lint` the second.
- **A sentence that is missing a piece.** "When ..." with no event, a missing field, a value that is not on the list. `veral`
  finds each one and tells you the line.
- **Hard-to-read requirements.** `veral show` prints every requirement as one plain sentence, so you can read the list as
  prose and see whether it says what you meant.

It does not judge whether a requirement is a good idea, and it does not check that two requirements agree. A pass means "this is in
a shape that can be reviewed", not "this is right". [Chapter 10](docs/10-what-a-pass-promises.md) says so in full.

## What you write

Here is one requirement and the scenario that verifies it, from the password reset example. Both are excerpts of
`examples/password-reset.veral`, which holds more. You write them as short lines of plain text, a field name and then its value:

```veral examples/password-reset.veral
Requirement R-5
    pattern    unwanted
    system     reset-service
    obligation shall
    if         a reset link is used a second time
    response   refuse the second use and leave the account unchanged.
    status     approved
    uses       reset-service
    serves     O-1
    uses       reset-link
    uses       account
```

```veral examples/password-reset.veral
Scenario S-2
    verifies   R-5
    given      A reset link has been used once.
    when       The same link is opened again.
    then       The link is refused.
    then       The password of the account is unchanged.
```

(Excerpt from `examples/password-reset.veral`.)

The words you will meet first:

- A **requirement** says what the system shall do. You write it as parts (its `pattern`, `if`, `response` and so on), and `veral`
  builds the sentence from them.
- A **scenario** is a concrete case that illustrates the expected behaviour. Its `verifies` line names the requirement.
- A requirement's **status** is `draft`, `approved` or `retired`. An approved one must have a scenario, or a **waiver**: a line
  that states why it has none.
- An **outcome** is a goal that requirements are for. A requirement says which ones it **serves**. An outcome is **adopted** when a
  named person has claimed it, and an approved requirement may serve only adopted outcomes.
- A **`uses`** line names a glossary entry that the requirement mentions. The **glossary** is the list of `Term` entries in the
  same file, one for each word the requirements rely on (here `reset-service`, `reset-link` and `account`). `veral` checks that each
  name on a `uses` line, and on the `system` line, is in the glossary. That is how the typo in step 6 is caught.

[Chapter 2](docs/02-requirements.md) explains the parts; [chapter 3](docs/03-outcomes-and-whys.md) explains outcomes.

## Try it in five minutes

**1. Get the code.** The language crate and guide live in the `veral-core` folder of this repository. Clone the repository and change into its root folder.

**2. Install Rust.** The usual way is [rustup](https://rustup.rs), the Rust installer. The repository asks for Rust 1.99 or
newer (`rust-version` in the root `Cargo.toml`) and picks the stable one (`rust-toolchain.toml`).

**3. Build and install it.** From the root of the repository (the folder that holds `Cargo.toml` and `veral-core/`):

```shell
cargo install --locked --path .
```

That puts a program called `veral` in Cargo's `bin` folder, which rustup normally puts on your path. If you would rather not
install it, build it with `cargo build --release -p veral` (also from the root of the repository) and run it by its path,
`../target/release/veral`, from the `veral-core` folder.

**4. Check the small example.** From now on, run every command from the `veral-core` folder (the one that holds `docs/` and
`examples/`):

```sh . docs/first/first.out
veral check docs/first/schema.veral docs/first/first.veral
```

(The words after the three backticks, such as `. docs/first/first.out`, are labels for the tests: they name the folder to run in
and the file the output is checked against. You can ignore them.)

This is a pass. It exits with 0 and prints what it read, what it checked and what it did not. Two words on its last line are
worth knowing first. The **glossary** is the list of named terms (`Term` entries) that the requirements are written in. **Slot
text** is the free words in a requirement's parts, such as the `if` and `response` lines. `veral` does not check that those words
use the glossary's terms.

```output docs/first/first.out
structure ok: 2 items in 1 file (1 Part, 1 Box)
checked:      well-formed; references resolve; ids match their patterns; 1 if-then rule
not checked:  requirements agreeing with each other; slot text matching the glossary; scenarios fitting their requirement; meaning per pattern
```

On the `checked:` line, "1 if-then rule" says that the schema declares one rule of that kind. It counts the rules the schema has,
not how many fired or failed.

The `not checked:` line lists what `veral` leaves to you. [Chapter 1](docs/01-getting-started.md) explains the other words on the
`checked:` line of a bigger example.

**5. Read a real set of requirements as sentences.** This is the web password reset, written with `veral`. `veral show` takes the
schema first, then the data files. This example splits its data over three files (people, outcomes and requirements), so the
command lists four files in all, and each file may refer to the others.

Each line it prints starts with a priority such as `tier 1`. A **tier** is a number that the outcomes file gives to each outcome,
and tier 1 comes first. The **derived priority** of a requirement is worked out by `veral show` from the outcomes it serves (the
lowest tier number among the adopted ones); you never write it in a file. It is **provisional** when none of those outcomes is
adopted yet, so the priority is only a guess. ([Chapter 5](docs/05-ranking.md) has the rule in full.)

```sh . examples/password-reset.show.txt
veral show examples/schema.veral examples/people.veral examples/outcomes.veral examples/password-reset.veral
```

It prints seven lines, one for each requirement, each beginning with the id, then the status and the scenarios that verify it. This
is the line for R-5, the requirement shown above (the fifth of the seven; the other six are in `examples/password-reset.show.txt`):

```output examples/password-reset.show.txt
R-5 (approved, tier 1, verified by S-2): If a reset link is used a second time, then the reset service shall refuse the second use and leave the account unchanged.
```

Its `verified by S-2` is the scenario above, and its "tier 1" comes from the outcome it serves, `O-1`.

**6. See a caught mistake.** In another test file a requirement names its system `servce` instead of `service`. That file has 20
faults on purpose, and `veral` lists every one. This is one of them:

```output docs/errors/data-faults.out
error: unknown-term
  data-faults.veral:51:16
  No Term is called `servce`.

  51 |     system     servce
     |                ^^^^^^

  Defined Term ids: service, t-1, t-2, t-3, t-4
  Did you mean `service`?
```

It says what is wrong, where (file, line, column), shows the line with `^` under the slip, and suggests the fix. The exit code
is 1 when something is wrong, so a script or a build can stop on it.
[Chapter 9](docs/09-errors.md) shows the messages you will meet and how to fix each.

## Check your own requirements

You can start from a copy of a worked example. From the `veral-core` folder:

1. Copy the command-line tool example's three data files to new files of your own, in a folder outside the repository. Leave the
   example itself unchanged:
   `mkdir ~/my-requirements`, then
   `cp examples/cli-tool/people.veral ~/my-requirements/my-people.veral`,
   `cp examples/cli-tool/outcomes.veral ~/my-requirements/my-outcomes.veral` and
   `cp examples/cli-tool/requirements.veral ~/my-requirements/my-requirements.veral`.
   They are written for the shared schema, `examples/schema.veral`, which you leave where it is.
2. Edit your new files, never the example's. In `my-requirements.veral`, replace the example's glossary terms, requirements and
   scenarios with your own. In `my-outcomes.veral`, replace the outcomes (their `standing` says whether someone has adopted them).
   In `my-people.veral`, replace the people with your own.
3. Check it: `veral check examples/schema.veral ~/my-requirements/my-people.veral ~/my-requirements/my-outcomes.veral ~/my-requirements/my-requirements.veral`.
   Read what it reports, fix a line, and run it again. `veral show` with the same four files prints your requirements as sentences.

**Or start from a file that is nearly empty.** `docs/errors/base.veral` is a small file of four blocks (a person, an outcome, a term
and a requirement). Its header says it holds no fault, and it is written for `examples/schema.veral`. Copy it with
`cp docs/errors/base.veral ~/my-requirements/my-start.veral`, run `veral check examples/schema.veral ~/my-requirements/my-start.veral`,
and then replace its blocks with your own. If the check reports anything, start from the copy above instead.

[Chapter 2](docs/02-requirements.md) teaches the full form of a requirement, and [chapter 9](docs/09-errors.md) explains each
message.

## Why this helps you

- **It reads every line, every time.** A reviewer's attention drifts by page ten. `veral` does not drift, so the dull mistakes
  (typos, dangling references, missing scenarios) stop reaching your review.
- **Your review goes to what only a person can judge**: whether the requirements are right.
- **The messages are plain.** Each says where, what and how to fix it, and never blames anyone.
- **It is small.** Your requirements are plain text files, and `veral` is one program.

## Why Veral, not a spreadsheet, a tracker or a linter

Each point below is something `veral` does by rule, and something a list of rows would let slip. Each can be run on the guide's
password reset example (the four files of step 5, from the `veral-core` folder).

- **A requirement that changed without anyone noticing.** A cell in a spreadsheet or a field in a tracker can be reworded and
  leave no trace in what depends on it. `veral emit` gives each requirement a hash of its content (chapter 11). Run
  `veral emit examples/schema.veral examples/people.veral examples/outcomes.veral examples/password-reset.veral --out spec.json --spec password-reset`,
  change one hashed value, run it again, and that requirement's hash and the digest change and no other item's does. Comments,
  blank lines, and the order of blocks change nothing.
- **An approved requirement that nothing verifies, or a goal nobody serves.** A tracker accepts the status "approved" whatever
  stands behind it. `veral check examples/schema.veral examples/people.veral examples/outcomes.veral examples/password-reset.veral`
  prints `1 referenced-by rule`: an approved requirement must be named by a scenario or carry a waiver. A requirement that
  breaks it is a fault and the exit code is 1, so a build stops on it ([chapter 4](docs/04-scenarios.md)). An adopted outcome that
  no requirement serves is not a fault; `veral lint` reports it.
- **Approval before anyone has adopted the goal.** The same command prints `1 gate rule`: an approved requirement may serve only
  adopted outcomes, so approving one early is refused with a message that names the line ([chapter 3](docs/03-outcomes-and-whys.md)).
- **A typo that looks like a new name.** A free-text cell takes "servce" without comment. `veral check` looks every `system` and
  `uses` name up in the glossary and answers with `unknown-term` and a suggestion, as step 6 shows.
- **Vague wording.** A word processor takes "should", "may" and a forty-word sentence. `veral lint examples/schema.veral
  examples/people.veral examples/outcomes.veral examples/password-reset.veral` flags a sentence over 25 words, the banned words
  `should`, `may`, `etc.`, `properly` and `as needed`, an obligation that is not `shall`, and a missing `source` line
  ([chapter 11](docs/11-veral-emit.md)).

What it does not do, so that you can weigh it fairly: it does not judge whether a requirement is right, and it does not check that
two requirements agree ([chapter 10](docs/10-what-a-pass-promises.md)).

## Where next

**The user guide is [docs/README.md](docs/README.md).** It has eleven short chapters, each with an example you can run, and the
three worked examples under [`examples/`](examples/). Start with [chapter 1](docs/01-getting-started.md). The full language
(grammar, rules, error catalogue) is [SPEC.md](SPEC.md).

## Reference

### The commands

```text
veral check <schema> <data>... [--format text|json]
veral show <schema> <data>...
veral emit <schema> <data>... --out <path> [--spec <name>]
veral lint <schema> <data>... [--all]
```

| Command | Exit 0 | Exit 1 | Exit 2 |
|---|---|---|---|
| `veral check` | Prints what it read, what it checked and what it did not. | Each fault on standard error. | The command cannot run: bad arguments, an unreadable file, or no block in the data files. |
| `veral check --format json` | One object, `{"format": "veral-check/1", "ok", "faults"}`, on standard output; standard error is empty. | The same object, with the faults. | As `check`. |
| `veral show` | Runs the same checks and prints each requirement as one sentence with its status, derived priority (its tier, perhaps marked provisional; defined in step 5 above) and scenarios. | The faults of `check`, or no requirement to show. | As `check`, or a schema without the shape `show` reads. |
| `veral emit` | Writes the compiled form `veral-spec/1` to `--out` ([chapter 11](docs/11-veral-emit.md)). | The faults of `check`; nothing is written and an older veral-spec file at `--out` is removed. | As `check`; also an input outside the working folder, `--spec` missing or not one word, and `--out` naming anything that is not a veral-spec file (an input, a directory, any other file): it is refused and left as it is. |
| `veral lint` | No finding. | One line for each finding, `<file>:<line>: R-5: <what to change>`, then a count; or nothing to look at (no requirement and no adopted outcome); or the faults of `check`. | As `check`, or a schema without the shape `show` reads. |

`veral lint` checks the length of the sentence (25 words), banned words, the obligation (`shall`) and the `source` line, and reports
an adopted outcome that no requirement serves (`<file>:<line>: O-6: <what to change>`). Active voice,
present tense and one thing in each sentence stay a human review.

### Known limits

A pass does not check that requirements agree with each other, that slot text matches the glossary, that a scenario fits its
requirement or has a test, or who wrote an outcome's words (SPEC.md section 10, L-2 to L-7; chapter 10 of the guide).

Tests: `cargo test -p veral` (they run the built program on `tests/fixtures/`, `examples/` and `docs/`).
