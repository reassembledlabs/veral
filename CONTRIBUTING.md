# Contributing

1. Build and test with `cargo test --workspace`; run `scripts/check.sh all` before you open a change.
2. Keep a change small and say what it does and why in its description.
3. Every behaviour you add or change gets a test that fails without it.
4. Use neutral placeholder text in tests and fixtures.
5. Contributions are licensed under the same terms as the project (MIT or Apache-2.0).

## Running the gates

Use the pinned Rust toolchain, Git, Bash, cargo-nextest (tested with 0.9.152)
and cargo-deny. Run `cargo deny fetch` to populate or refresh the advisory
database. The default age limit is 30 days. `scripts/check.sh all` runs rustfmt,
Clippy with warnings denied, nextest with no skips, the [README walkthrough](scripts/check-onboarding.sh),
the [draft binder pilot](veral-core/specs/toolchain/README.md) and cargo-deny.
A partial selection such as `scripts/check.sh tests` exits 3 even on success.

Use `scripts/breach-demos.sh --list` to find targeted mutation checks. Run a group
with `scripts/breach-demos.sh --group <name>`. If changing a documented command,
update its runnable example and include the failing case in your review notes.

## Sharing evaluation results

[Open an issue](https://github.com/reassembledlabs/veral/issues/new/choose) with
the command, expected result and smallest reproducible example. Feedback about
where you stopped is useful even when nothing crashed. Redact private requirements,
credentials, user paths and internal repository names before posting.
