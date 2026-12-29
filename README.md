# Veral

**Catch changes to accepted tests even when CI stays green.**

[![Linux CI](https://github.com/reassembledlabs/veral/actions/workflows/linux.yml/badge.svg)](https://github.com/reassembledlabs/veral/actions/workflows/linux.yml)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#licence)

A password reset link must work only once. On a second attempt, the service
must **refuse the request** and **leave the password unchanged**. A reviewer
checks both assertions. Weeks later, someone removes the second assertion.
Both tests still pass. The reviewer’s original concern has disappeared from CI.

**Veral is a CLI for recording which tests a team accepted for a requirement
and flagging when that evidence changes.** It gives the next reviewer a way
to ask whether the tests still check what the team agreed to.

[Explore the example without installing](docs/evaluating.md) · [Run the demo](#try-it-from-the-repository-root) · [Write a requirement](veral-core/docs/01-getting-started.md)

## Try it from the repository root

On macOS or Linux, use Bash, Git, Rust 1.99.1 with Cargo (pinned for [rustup](https://rustup.rs/))
and [cargo-nextest](https://nexte.st/docs/installation/) (tested with 0.9.152).

```shell
scripts/demo.sh
```

Watch for `S-2 app: bound`, then **2 passed** again, then `S-2 app: hole judge-changed`.
Strict verification exits **1** because the accepted test file changed. The script
checks that exit and returns 0 on success. It builds from source, creates a temporary
Git repository and removes it on exit. The first build may download dependencies.

[Follow the commands](veral-verify/README.md) · [Read the tests](examples/reset/s_2.rs) · [Inspect the config](examples/reset/veral.config.veral)

## What gets accepted?

A team writes a **requirement** describing the behavior it wants. A **scenario**
gives a concrete example of that behavior. In the [password reset example](veral-core/README.md#what-you-write),
requirement R-5 covers the whole account. Scenario S-2 checks the password.
Whether that example covers enough of the account is a decision for the team.

When a reviewer accepts a set of tests for a scenario, Veral records that link
as a **binding**. Later, it checks the requirement, scenario, test file and harness
against the accepted versions and reads test results for the current source tree.
That lets a developer or coding agent change the implementation while keeping
the reviewed checks in place.

Even a comment edit in the test file can trigger review. Veral cannot judge whether
the tests capture the requirement, authenticate the name supplied to `--by`, or
establish that a human reviewed adequate evidence. [See which changes trigger review](docs/evaluating.md#what-would-bring-this-back-to-review).

## Check requirements without a test runner

Install the CLI from the checkout with `cargo install --locked --path .`.
With Cargo's bin directory on your PATH, run this from the repository root in Bash.

```shell
(
  set -e
  mkdir -p target
  cd veral-core
  set -- examples/schema.veral examples/people.veral examples/outcomes.veral examples/password-reset.veral
  veral check "$@"
  veral show "$@"
  veral emit "$@" --out ../target/password-reset.json --spec password-reset
)
```

`check` validates structure and references. `show` renders the EARS sentences.
`emit` writes a deterministic `veral-spec/1` artifact with item hashes.
For a separate wording review, this example deliberately produces **six findings (exit 1)**.
Five approved requirements lack a source, and R-3 exceeds 25 words.

```shell
(cd veral-core && veral lint examples/schema.veral examples/people.veral examples/outcomes.veral examples/password-reset.veral)
```

## Where to go next

| Goal | Start here |
|---|---|
| Decide whether to adopt Veral | [Review tradeoffs](docs/evaluating.md#is-the-extra-review-worth-it) · [Draft binder pilot](veral-core/specs/toolchain/README.md) |
| Define terms, outcomes, requirements and scenarios | [Language guide](veral-core/docs/README.md) · [Examples](veral-core/README.md) · [Language specification](veral-core/SPEC.md) |
| Connect a Rust project to cargo-nextest and its JUnit output | [Verification guide](veral-verify/README.md) · [Record formats and exit codes](veral-verify/FORMATS.md) |
| Understand the limits | [What a pass promises](veral-core/docs/10-what-a-pass-promises.md) |
| Build or report friction | [Contributing and quality gates](CONTRIBUTING.md) · [Issues](https://github.com/reassembledlabs/veral/issues) |

The `veral` binary unifies `veral-core` and `veral-verify`. Requirements can describe any
system. The implemented test adapter is Rust with cargo-nextest JUnit.
The workspace forbids unsafe Rust and uses three direct external dependencies
(`regex`, `serde_json` and `sha2`).

Built by [Reassembled Labs](https://www.reassembledlabs.com).

## Licence

Choose [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE).
