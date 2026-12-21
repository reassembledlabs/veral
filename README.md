# Veral

**Check structured requirements and verify that bound tests actually prove them.**

*(From Latin `ver-`, true. Built by [Reassembled Labs](https://reassembledlabs.com).)*

AI coding agents made generating code and tests cheap. They also made it easy to end up with a green test suite that tests something other than what you asked for—or a specification that silently drifted from the codebase.

**Veral** is a single Rust CLI that closes the loop between human-owned intent, structured requirements, and real test runs:

1. **Write & check requirements (`*.veral`):** Plain, indentation-based files checked against a schema (`Term` glossary, EARS requirement slots, human-adopted `Outcome` gates, and `Scenario` links). Every requirement compiles to a deterministic, content-hashed artifact (`veral-spec/1`).
2. **Bind & verify against tests:** Scaffold test stubs, run your test suite against a deterministic tree fingerprint, require red-then-green assertion evidence, lock accepted bindings in an append-only event log, and fail CI the moment a requirement, glossary term, test file, or harness drifts.

---

## Quick look

```shell
# 1. Check requirements, render plain-English sentences, lint wording, and emit hashes
cd veral-core
veral check examples/schema.veral examples/people.veral examples/outcomes.veral examples/password-reset.veral
veral show  examples/schema.veral examples/people.veral examples/outcomes.veral examples/password-reset.veral
veral lint  examples/schema.veral examples/people.veral examples/outcomes.veral examples/password-reset.veral
veral emit  examples/schema.veral examples/people.veral examples/outcomes.veral examples/password-reset.veral \
  --out spec.json --spec password-reset
```

Then, in a repository configured with your own `veral.config.veral` and test root (for example `root-a`; see [`veral-verify/README.md`](veral-verify/README.md)), using the `spec.json` emitted in step 1:

```shell
# 2. Scaffold scenario stubs, record red/green runs against a tree fingerprint, accept, and verify
veral stubs  <veral.config.veral> <root> spec.json
veral run    <veral.config.veral> <root> spec.json records -- cargo nextest run
veral accept <veral.config.veral> <root> spec.json S-1 locks records records/green.json tdd --red records/red.json --by you
veral verify <veral.config.veral> spec.json records locks verdict.jsonl --strict
```

When something changes later, `veral verify` tells you *exactly* what broke—`stale-requirement`, `stale-scenario`, `judge-changed`, `harness-changed`, `unproven`, `failing`, `not-run`, or `orphan`—rather than letting a stale green build slip past.

---

## Workspace layout

| Crate | Role | Start here |
|---|---|---|
| **`veral`** (root) | Single unified CLI binary (`veral check\|show\|lint\|emit\|stubs\|run\|red\|accept\|verify\|...`) | `cargo install --path .` |
| **`veral-core`** | Language parser, schema validator, EARS renderer, linter, and `veral-spec/1` emitter | [`veral-core/README.md`](veral-core/README.md) · [User guide](veral-core/docs/README.md) · [`SPEC.md`](veral-core/SPEC.md) |
| **`veral-verify`** | Tree fingerprinting, stub generation, test runner & Rust/JUnit adapter, acceptance lock/events, and `verify` | [`veral-verify/README.md`](veral-verify/README.md) · [`FORMATS.md`](veral-verify/FORMATS.md) |

### Engineering discipline
- **Three external dependencies** across the entire workspace (`regex`, `serde_json`, `sha2`).
- **`unsafe_code = "forbid"`**, `clippy::pedantic = "deny"`, `missing_docs = "deny"`, and offline `cargo-deny` advisory/license checks.
- **`scripts/breach-demos.sh`** breaks each guarded rule in a temporary copy and proves that the test named for that rule actually fails.

### What a pass does *not* prove
Veral is explicit about its boundaries. A green `veral check` does not prove that two requirements agree with each other or that prose matches the glossary outside `system`/`uses`. `veral verify` records the name passed to `--by` but does not authenticate human identity on its own; keep lock and event files under normal repository review. See [Chapter 10: What a pass promises, and what it does not](veral-core/docs/10-what-a-pass-promises.md) and [`veral-verify/FORMATS.md`](veral-verify/FORMATS.md).

---

## Build and test

Requires Rust 1.99 or newer (`rust-toolchain.toml` pins the stable release) and `git`.

```shell
cargo install --path .
cargo test --workspace
```

Run every repository gate (format, clippy, nextest, and offline `cargo-deny`):

```shell
scripts/check.sh all
```

Individual gates: `scripts/check.sh format`, `lint`, `tests`, or `deny`. To verify the breach demos: `scripts/breach-demos.sh --list` or `scripts/breach-demos.sh --group <name>`.

---

## Licence

Dual-licensed under **MIT** or **Apache-2.0**, at your option: [LICENSE-MIT](LICENSE-MIT) and [LICENSE-APACHE](LICENSE-APACHE).
