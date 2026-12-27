# Veral

**Catch changes to accepted tests even when CI stays green.**

[![Linux CI](https://github.com/reassembledlabs/veral/actions/workflows/linux.yml/badge.svg)](https://github.com/reassembledlabs/veral/actions/workflows/linux.yml)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#licence)

A reused password reset link must be refused **and** leave the password unchanged.
Delete the assertion that checks the password. Both tests still run and pass.
What would tell a reviewer that the second obligation lost its check?

Veral links structured requirements to scenario tests. It compares the current test file
and claimed test IDs with the accepted binding. In this example, `veral verify --strict`
reports `judge-changed` and exits **1**.

## Try it from the repository root

On macOS or Linux, use Bash, Git, Rust 1.99.1 with Cargo (pinned for [rustup](https://rustup.rs/))
and [cargo-nextest](https://nexte.st/docs/installation/) (tested with 0.9.152).

```shell
scripts/demo.sh
```

Watch for `S-2 app: bound`, then **2 passed** again, then `S-2 app: hole judge-changed`.
The script checks the expected exit and returns 0 on success. It builds from source,
creates a temporary Git repository and removes it on exit. The first build may download dependencies.

[Follow the commands](veral-verify/README.md) · [Read the tests](examples/reset/s_2.rs) ·
[Inspect the config](examples/reset/veral.config.veral) · [Write a requirement](veral-core/docs/01-getting-started.md)

## What a green result means

A test runner checks the assertions that are still there. Veral also checks which
version of the test was accepted, what it was linked to, and which results belong to
the current source tree. Even a comment edit can trigger review. A weak test can
still be accepted. Veral cannot determine whether a test captures the meaning of a
requirement, authenticate the name supplied to `--by`, or establish that a human
reviewed adequate evidence. Protect the tests, configuration, locks and events in code review.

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
| Define terms, outcomes, requirements and scenarios | [Language guide](veral-core/docs/README.md) · [Examples](veral-core/README.md) · [Language specification](veral-core/SPEC.md) |
| Connect a Rust project to cargo-nextest and its JUnit output | [Verification guide](veral-verify/README.md) · [Record formats and exit codes](veral-verify/FORMATS.md) |
| Understand the limits | [What a pass promises](veral-core/docs/10-what-a-pass-promises.md) · [Draft binder pilot](veral-core/specs/toolchain/README.md) |
| Build or report friction | [Contributing and quality gates](CONTRIBUTING.md) · [Issues](https://github.com/reassembledlabs/veral/issues) |

The `veral` binary unifies `veral-core` and `veral-verify`. Requirements can describe any
system. The implemented test adapter is Rust with cargo-nextest JUnit.
The workspace forbids unsafe Rust and uses three direct external dependencies
(`regex`, `serde_json` and `sha2`).

Built by [Reassembled Labs](https://www.reassembledlabs.com).

## Licence

Choose [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE).
