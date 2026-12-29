# Binding tests with Veral

For the reasoning behind the two assertions, [follow the password reset decision](../docs/evaluating.md).
To see the actual test runs, run `scripts/demo.sh` from the repository root with [these prerequisites](../README.md#try-it-from-the-repository-root).
The [script](../scripts/demo.sh) is the executable walkthrough. It uses the
[reset config](../examples/reset/veral.config.veral), [scenario tests](../examples/reset/s_2.rs)
and [nextest profile](../.config/nextest.toml). Only the Rust adapter for cargo-nextest
JUnit is implemented. Other language names in the config schema do not imply runner support.

## How the loop works

1. **Choose the scope.** The script takes the glossary, R-5 and S-2 from
   [password reset](../veral-core/examples/password-reset.veral) and emits `spec.json`
   with `--spec reset`. Use the same spec ID in the config and scenario header.
   The example models only the second attempt. A mutable string stands in for the password.
2. **Generate and implement.** `stubs` creates `tests/scenarios/main.rs` and `s_2.rs`.
   Replace the stub including its marker. Under `stubs ids`, each `then` gets its own
   test (`then_1` and `then_2`). Stub panics do not qualify as assertion failures.
3. **Record red.** Commit the failing implementation and tests in the temporary repo.
   Give `run` an **absolute** record folder and `--run-id red`. After `--` the child
   command is `cargo nextest run --locked --profile scenarios --no-fail-fast`.
   The profile writes `target/nextest/scenarios/junit.xml` with retries disabled.
   The default profile here leaves that file missing. Let both tests finish.
   A valid record can contain a failed child run. Check the outcomes.
4. **Record green.** Change only the implementation and repeat with `--run-id green`.
   The two records are `run.app.red.json` and `run.app.green.json`. Without an ID,
   use the filename printed by `run`. Reusing an ID in the same root and folder is refused.
5. **Review and accept.** `red check` compares claimed IDs and requires assertion
   failures in red. `accept` checks green against the current tree. For `tdd` give it
   `--red`, `--red-commit` (the Git commit captured before the fix) and `--repo`
   (the repository containing it). Veral checks the committed tree and scenario file
   in a detached worktree. Create the lock directory first. Acceptance appends to
   `veral.app.events` and updates `veral.app.lock`. The demo's `--by demo` is a
   disposable example identity. Review the actual assertions before accepting real work.
6. **Verify again after edits.** Re-emit changed specifications and run tests on the
   current tree with a fresh run ID. The demo removes one assertion without deleting
   either test. The successful rerun rules out a missing run as the explanation.
   Strict verification reports `judge-changed` solely because the scenario file changed.
   Review the diff before deciding whether to restore the check or accept a new binding.

Config paths are relative to the config folder. Run the child from the project root.
Include implementation and test inputs in `tree`, identify shared test infrastructure
in `harness` and keep generated outputs outside the fingerprint. Only declare disposable
results. [Read the overwrite rules first](FORMATS.md#before-you-use-it-what-veral-deletes-and-overwrites).

## Reading the verdict

`verify` reads records for the current fingerprint, writes a JSON-lines verdict and reports
reasons in a fixed order. Strict mode exits 1 for counted holes. Orphans and duplicates
fail either mode. A refusal exits 2. Draft-only scenarios are not counted.

- `no-file`, `unaccepted`, `stub`, `unproven`
- `stale-scenario`, `stale-requirement` (a linked requirement or glossary `Term` changed)
- `judge-changed` (the scenario test file changed or gained unclaimed tests)
- `harness-changed` (harness, config root, or spec hash changed—update explicitly with `veral accept-harness`)
- `failing`, `skipped`, `not-run`, `undecided`

---

## Commands provided by `veral-verify`

All commands are invoked through the unified `veral` binary:

| Command | Purpose |
|---|---|
| `veral stubs` | Scaffold or update scenario test stubs for a root |
| `veral run` | Fingerprint the tree, run a test command, and write a run record |
| `veral red check` | Check matching IDs and red assertion failures |
| `veral accept` | Record an acceptance event and lock row for one scenario |
| `veral accept-harness` | Re-lock all scenarios in a root after an intentional harness/config update |
| `veral verify` | Check every requirement/scenario pair and write a canonical verdict file (`--strict` exits 1 on holes) |
| `veral fingerprint` | Print the current tree fingerprint and effective ignore list |
| `veral read` | Shape-check a `spec`, `lock`, `run-record`, `events`, `approval`, `implements`, or `config` file |

## Safety & limits

- **`veral run` deletes declared `results` paths** before running tests (refusing paths that overlap the config, record folder, or `veral.*.lock`/`veral.*.events` files). Declare only test outputs under `results`.
- **Authorship is repository-governed:** `veral accept` records the `--by` name you pass; protect `veral.<root>.lock` and `veral.<root>.events` with normal code review.
- **Full specification:** [`FORMATS.md`](FORMATS.md) (every `example` block in `FORMATS.md` is verified byte-for-byte by `tests/formats*.rs`).
