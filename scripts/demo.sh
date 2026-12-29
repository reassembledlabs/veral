#!/bin/bash
# All mutable state, including the demo's Git objects and Cargo targets, is disposable.
set -euo pipefail
die() { echo "demo: $*" >&2; exit 1; }
cd "$(dirname "$0")/.."
root=$(pwd -P)
for tool in git cargo rustc; do
    command -v "$tool" >/dev/null || die "Install Git and Rust 1.99.1 (rustup). Missing $tool."
done
rustc --version >/dev/null || die "Run rustup toolchain install 1.99.1"
cargo nextest --version >/dev/null 2>&1 || die "Install cargo-nextest: cargo install --locked cargo-nextest --version 0.9.152"

# In particular, do not inherit a hook's index or work tree.
for name in "${!GIT_@}"; do unset "$name"; done
export GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null
unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR CARGO_BUILD_TARGET
work=$(mktemp -d /tmp/veral-demo.XXXXXXXX)
trap 'rm -rf "$work"' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
export TMPDIR="$work" CARGO_TERM_COLOR=never NEXTEST_COLOR=never
echo "Building Veral in a temporary directory..."
cargo build --quiet --locked -p veral --target-dir "$work/build" || die "Check your Rust toolchain and run cargo fetch --locked."
v=$work/build/debug/veral
mkdir -p "$work/app/tests/scenarios" "$work/app/.config" "$work/app/src" "$work/app/locks"
cd -P "$work/app"
records=$PWD/records
sample=$root/examples/reset
cp "$sample/Cargo.toml.in" Cargo.toml
cp "$sample/veral.config.veral" .
export CARGO_TARGET_DIR="$PWD/target"
cp "$root"/rust-toolchain.toml .
cp "$root"/.config/nextest.toml .config/
cp "$root"/veral-core/examples/{schema,people,outcomes}.veral .
awk '/^Requirement / || /^Scenario / {skip=($2!="R-5" && $2!="S-2")} !skip' \
    "$root/veral-core/examples/password-reset.veral" > reset.veral
cfg=veral.config.veral
echo "1. A used reset link must be refused AND leave the password unchanged."
"$v" show schema.veral people.veral outcomes.veral reset.veral
"$v" emit schema.veral people.veral outcomes.veral reset.veral --out spec.json --spec reset
"$v" stubs "$cfg" app spec.json
testfile=tests/scenarios/s_2.rs
grep -Fq '//! veral-stub:' "$testfile"
cp "$sample/s_2.rs" "$testfile"
grep 'assert' "$testfile"
cp "$sample/red.rs" src/lib.rs
cargo generate-lockfile --offline
git init -q --template=
git add -f src tests Cargo.toml Cargo.lock .config rust-toolchain.toml *.veral
git -c user.name=demo -c user.email=demo@example.invalid commit -qm "Fail both checks for a reused link"
commit=$(git rev-parse HEAD)

run_tests() {
    log=$work/$1.log
    "$v" run "$cfg" app spec.json "$records" --run-id "$1" -- \
        cargo nextest run --locked --profile scenarios --no-fail-fast > "$log" 2>&1 \
        || { cat "$log" >&2; die "Failed to record $1"; }
    grep -E 'Summary|^run app:' "$log"
    grep -Fq "claimed 2, record run.app.$1.json" "$log" || die "Expected both scenario tests"
    if [ "$1" = red ]; then
        grep -Fq '2 tests run: 0 passed, 2 failed' "$log" || die "Expected two failures"
    else
        grep -Fq '2 tests run: 2 passed' "$log" || die "Expected two passes"
        grep -Fq '"exit_code":0' "$records/run.app.$1.json" || { cat "$log" >&2; die "Expected green"; }
    fi
}
verify() {
    "$v" verify "$cfg" spec.json "$records" locks "$1.jsonl" --strict
}

echo "2. Red commit $commit allows reuse and overwrites the password."
run_tests red
echo "3. Refuse reuse without writing. Run the same two tests."
cp "$sample/green.rs" src/lib.rs
run_tests green
red=$records/run.app.red.json
green=$records/run.app.green.json
"$v" red check "$cfg" app spec.json S-2 "$red" "$green"
"$v" accept "$cfg" app spec.json S-2 locks "$records" "$green" tdd \
    --red "$red" --red-commit "$commit" --repo "$PWD" --by demo
verify before
grep -Fq '"scenario":"S-2","state":"bound"' before.jsonl

echo "4. Remove just the password check. Both test IDs still run."
grep 'assert_eq!' "$testfile" | sed 's/^/-/'
sed '/assert_eq!/d' "$testfile" > "$work/weaker.rs"
mv "$work/weaker.rs" "$testfile"
run_tests weaker
status=0
verify after || status=$?
[ "$status" = 1 ] || die "Expected strict exit 1, got $status"
grep -Fq '"reasons":["judge-changed"],"red_kind":"tdd","root":"app","scenario":"S-2"' after.jsonl \
    || die "Expected only judge-changed for S-2"
echo "Strict verification exited 1. Review the changed test file."
echo "Veral detects a change. A reviewer decides whether the assertions are adequate."
