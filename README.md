# Veral

[![Linux CI](https://github.com/reassembledlabs/veral/actions/workflows/linux.yml/badge.svg)](https://github.com/reassembledlabs/veral/actions/workflows/linux.yml)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#licence)

**Veral is an open-source command-line tool that connects software requirements
to the tests your team has reviewed and accepted.** It flags changes to that
evidence, even when the tests still pass.

The name comes from the Latin root *ver-*, meaning “true.” Veral is built by
[Reassembled Labs](https://www.reassembledlabs.com).

## Why look beyond a green build?

When a developer or an AI coding agent changes an implementation and its tests
in the same pull request, reviewers face two questions. Do the tests pass?
**Do they still check what we agreed on?**

CI usually answers the first question. To answer the second, you need to know
what the team originally asked for and which checks it agreed to rely on.
Veral keeps that record alongside your code.

[Run the demo](#try-it-from-the-repository-root) · [Explore without installing](docs/evaluating.md) · [Write a requirement](veral-core/docs/01-getting-started.md)

## What can disappear from a passing test?

Consider a password reset link that should work only once. If someone tries it
again, the service must refuse the request and leave the account unchanged.
Why check both? A service could save the new password **before** returning an error.

You review two tests for that reason. One checks the refusal. The other checks that the password
stayed the same. Weeks later, someone removes the password assertion but leaves
the test function in place. CI still reports **two tests passed**.

## How Veral keeps that decision visible

1. **Describe the behavior.** In a plain-text `.veral` file, [requirement R-5](veral-core/README.md#what-you-write)
   states the rule. Scenario S-2 gives a concrete example with a used link and two
   expected results. `veral check` validates the structure and references.
2. **Record what you reviewed.** Run the [scenario tests](examples/reset/s_2.rs).
   If you accept them as evidence for S-2, `veral accept` records that connection,
   called a *binding*, along with the test IDs and hashes of the reviewed inputs.
3. **Check the next change.** After a fresh run, `veral verify --strict` compares
   the requirement, scenario, test file and harness with the accepted versions.
   When the assertion disappears, Veral flags the changed file for review even
   though both tests passed.

Even a comment edit in the test file can trigger the same signal.
You still decide whether checking the password covers enough of the account.
Veral records the name supplied to `--by` without authenticating it or establishing
that a human reviewed adequate evidence. [See which changes trigger review](docs/evaluating.md#what-would-bring-this-back-to-review).

## Try it from the repository root

The demo recreates that change in a temporary Git repository. It records both
assertions failing, then passing after a fix, before removing the password check.

On macOS or Linux, use Bash, Git, Rust 1.99.1 with Cargo (pinned for [rustup](https://rustup.rs/))
and [cargo-nextest](https://nexte.st/docs/installation/) (tested with 0.9.152).

```shell
scripts/demo.sh
```

Watch for `S-2 app: bound`, then **2 passed** again, then `S-2 app: hole judge-changed`.
Strict verification exits **1** because the accepted test file changed. The script
checks that exit and returns 0 on success. It removes the temporary repository on exit.
The first build may download dependencies.

[Follow the commands](veral-verify/README.md) · [Read the tests](examples/reset/s_2.rs) · [Inspect the config](examples/reset/veral.config.veral)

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

## Licence

Choose [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE).
