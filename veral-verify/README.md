# veral-verify

The verification and test-binding engine behind `veral`. It reads a compiled specification (`spec.json`, format `veral-spec/1`), binds each `Scenario` to real test code, fingerprints the repository tree, records test runs and human acceptances, and fails verification when requirements, scenarios, tests, or the test harness drift.

For the byte-for-byte wire specification (hashes, canonical JSON, tree fingerprints, lock rows, event lines, and exit codes), see [`FORMATS.md`](FORMATS.md).

---

## How the loop works

1. **Declare your roots in a Veral config (`veral.config.veral`).**
   Each `Spec` points to its `.veral` schema and files; each `Root` names a test root, scenario directory, hashed source `tree`, `harness` paths, `ignore` paths, and `results` paths. The config itself is parsed through `veral emit` so every `Spec` and `Root` carries a deterministic `h2:` hash.

2. **Generate scenario stubs (`veral stubs`).**
   ```shell
   veral stubs veral.config.veral root-a spec.json
   ```
   Creates scenario test files stamped with `//! veral: <spec>:<scenario>` and a `//! veral-stub:` marker so `verify` refuses to count an unimplemented stub as bound.

3. **Run tests against a tree fingerprint (`veral run`).**
   ```shell
   veral run veral.config.veral root-a spec.json records -- cargo nextest run
   ```
   Deletes declared `results` paths before starting, computes a deterministic SHA-256 fingerprint of the source tree, runs the test command, parses the JUnit/Rust adapter output, and writes an immutable run record under `records/`.

4. **Check red-then-green evidence (`veral red check`) and accept (`veral accept`).**
   ```shell
   veral red check veral.config.veral root-a spec.json S-1 records/red.json records/green.json
   veral accept    veral.config.veral root-a spec.json S-1 locks records records/green.json tdd \
     --red records/red.json --by you
   ```
   `accept` appends a canonical JSON line to `veral.<root>.events` first, then updates `veral.<root>.lock` with the scenario pin, requirement hashes, referenced `Term` hashes, test file hash, harness hash, and claimed test IDs.

5. **Verify in CI (`veral verify`).**
   ```shell
   veral verify veral.config.veral spec.json records locks verdict.jsonl --strict
   ```
   Reads only run records matching the *current* tree fingerprint and emits a canonical JSON-lines verdict. Any drift is surfaced with an explicit hole reason:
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
| `veral red check` | Confirm a red record failed by assertion on the same test IDs as the green record |
| `veral accept` | Record an acceptance event and lock row for one scenario |
| `veral accept-harness` | Re-lock all scenarios in a root after an intentional harness/config update |
| `veral verify` | Check every requirement/scenario pair and write a canonical verdict file (`--strict` exits 1 on holes) |
| `veral fingerprint` | Print the current tree fingerprint and effective ignore list |
| `veral read` | Shape-check a `spec`, `lock`, `run-record`, `events`, `approval`, `implements`, or `config` file |

## Safety & limits

- **`veral run` deletes declared `results` paths** before running tests (refusing paths that overlap the config, record folder, or `veral.*.lock`/`veral.*.events` files). Declare only test outputs under `results`.
- **Authorship is repository-governed:** `veral accept` records the `--by` name you pass; protect `veral.<root>.lock` and `veral.<root>.events` with normal code review.
- **Full specification:** [`FORMATS.md`](FORMATS.md) (every `example` block in `FORMATS.md` is verified byte-for-byte by `tests/formats*.rs`).
