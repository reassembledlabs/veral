# The Veral user guide

`veral` checks requirements that you write in plain text files, and prints them as sentences. It finds the slips a tired reviewer
skims past: a name that does not exist, an approved requirement that nothing verifies, a goal that nobody has adopted. It does not
judge whether a requirement is a good idea.

This guide is for engineers with strong product management instincts who have never seen it. You can use it right now: build it,
run one command on a small example, and read the result, all in [chapter 1](01-getting-started.md). Each chapter shows a small
example before it explains it, so you can stop after any chapter and still have learned something that works.

**Is it worth learning?** The section ["Why Veral, not a spreadsheet, a tracker or a linter"](../README.md#why-veral-not-a-spreadsheet-a-tracker-or-a-linter)
in the README lists what it catches that a list of rows lets slip, each with a command you can run.

**Short on time?** Read chapter 1, then chapter 2 to write your own requirements, and chapter 9 when a message puzzles you. The rest
you can read when you need it.

Every file and every output quoted in the guide is real, not retyped.

| Chapter | What it covers |
|---|---|
| [1. Getting started](01-getting-started.md) | Build it, write a first file, run `veral check`, read the pass message. |
| [2. Writing requirements with the EARS slots](02-requirements.md) | Terms, the six patterns, the slot table, and why a pattern uses only its slots. |
| [3. Outcomes and whys](03-outcomes-and-whys.md) | `standing`, adoption, the Person file, `serves`, the gate and the placeholder rule. |
| [4. Scenarios and `verifies`](04-scenarios.md) | The orphan check, approval and waivers. |
| [5. Ranking in tiers](05-ranking.md) | Tiers, `allow` and `require`, derived priority and "provisional". |
| [6. Schemas](06-schemas.md) | Classes, enums, marks, patterns, the rule forms, `slots`, `summary` and `rank`. |
| [7. Comments](07-comments.md) | Where a `#` starts a comment and where it is text. |
| [8. Reading `veral show`](08-veral-show.md) | The sentence and the brackets in front of it. |
| [9. The error messages you will meet](09-errors.md) | The messages a person writing requirements meets, with real output, what each means and how to fix it. |
| [10. What a pass promises, and what it does not](10-what-a-pass-promises.md) | The pass message and the known limits, in plain words. |
| [11. `veral emit`, `veral lint` and `check --format json`](11-veral-emit.md) | The compiled form for other tools, its hashes, the lint, and the faults as JSON. |

## The worked examples

Three complete example sets, each of which passes `veral check`:

- [`examples/password-reset.veral`](../examples/password-reset.veral): a web password reset, all six patterns.
- [`examples/bookmarks/`](../examples/bookmarks/README.md): a bookmarks REST API.
- [`examples/cli-tool/`](../examples/cli-tool/README.md): a small countdown timer for the command line.

They use placeholder text only. Every `why`, `evidence` and `waiver` is a visible `TODO` marker or a marked `SAMPLE: ...`,
never a reason that someone invented for you.

## The reference

The language in full, with its grammar, rules and error catalogue, is [SPEC.md](../SPEC.md). This guide is the readable way in.

## For contributors

Every quoted file and every quoted output in the guide is tested (`veral-core/tests/docs.rs`): each is a real file or a real run, and a
test compares each quoted block with the one file it names. The prose around them is not tested.

[`specs/toolchain/`](../specs/toolchain/README.md) holds the requirements of the binder (`veral`), written in `veral` itself:
`binder.veral`. Every requirement is `draft`. It is not part of the guide. Its README gives the command that checks it.
