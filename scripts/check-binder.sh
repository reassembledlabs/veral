#!/bin/bash
# No acceptance writes. Check the draft bindings against a real scenario run.
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="$PWD/target"
cargo build --locked -p veral
v=target/debug/veral
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/locks"
spec=$work/binder.json
"$v" emit veral-core/examples/{schema,people,outcomes}.veral veral-core/specs/toolchain/binder.veral \
    --out "$spec" --spec binder
"$v" run binder.config.veral engine "$spec" "$work/records" --run-id pilot -- \
    cargo nextest run --locked --profile scenarios -p veral-verify --test scenarios
grep -Fq '"exit_code":0' "$work/records/run.engine.pilot.json"
"$v" verify binder.config.veral "$spec" "$work/records" "$work/locks" "$work/verdict" --strict > "$work/report" \
    || { cat "$work/report"; exit 1; }
grep -E '^(tests engine|S-(24|45) |counts:)' "$work/report"
grep -Fxq 'tests engine: 2 claimed, 0 plain' "$work/report"
for scenario in S-24 S-45; do
    grep -Fxq "$scenario engine: hole unaccepted [unaccepted] (draft: not counted)" "$work/report"
done
for id in 24 45; do
    grep -Fq "\"outcome\":\"pass\",\"test_id\":\"veral-verify::scenarios s_${id}::" "$work/records/run.engine.pilot.json"
done
