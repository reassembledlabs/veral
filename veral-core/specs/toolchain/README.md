# Checking Veral with Veral

[The binder specification](binder.veral) has 139 draft requirements and 62 scenarios.
It still refers to the **sample** O-1 in [the example outcomes](../../examples/outcomes.veral).
Nobody has adopted a project outcome or accepted a binding through this pilot.

From the repository root run `scripts/check-binder.sh`. It emits the full spec, runs
two Rust integration tests with the scenarios profile, and checks the real run
record and strict report against an empty temporary lock directory. The script
expects two claimed passing tests and two specific **unaccepted** draft pairs.
All 62 scenarios are excluded from the strict count. Zero counted holes here gives
no assurance of coverage.

| Scenario | Draft requirements | What to review |
|---|---|---|
| [S-24](../../../veral-verify/tests/scenarios/s_24.rs) | R-54, R-55, R-56 | Change a scenario file, scenario pin and requirement hash separately and together. Check the exact reasons and strict failure. |
| [S-45](../../../veral-verify/tests/scenarios/s_45.rs) | R-133, R-134 | Exclude an old pass, observe a current failure, then add a conflicting current pass and expect `undecided`. |

These exercise the binder via its public API. Inside each test the existing project
fixture supplies synthetic inputs to the verifier under test. Those fixtures are
never evidence for accepting Veral itself. The outer nextest run is real.
These five fit two whole scenarios and cover both judge integrity and evidence
selection. They do not exercise Git provenance or the full Rust adapter.

## Decisions before adoption

1. The maintainer must write or endorse a real outcome, name the accountable person
   and supply adoption evidence. Replace sample people and outcomes in both the
   [config](../../../binder.config.veral) and [emit inputs](../../../scripts/check-binder.sh).
   Review the other drafts' shared reference to O-1 before changing its meaning.
2. Review the five obligations, both scenarios, the assertions, and the tree and harness
   boundaries (including shared fixture code). Decide which requirements to approve.
   A scenario with any approved requirement becomes countable.
3. Decide the provenance policy. `origin existing` permits an explicit `none` baseline
   for existing code without historical red evidence. It gives no test-first assurance.
   If that is insufficient, leave the bindings pending until genuine red and green
   development evidence exists. Never label a reconstructed run as historical TDD.
4. After review, record a fresh green run, accept each scenario personally with the
   chosen evidence and a reviewed `--by` name, and version the resulting lock and
   event files together. Change the pilot to read those reviewed files and require
   both pairs bound. Keep CI read-only and confirm a judge edit fails strict verification.
