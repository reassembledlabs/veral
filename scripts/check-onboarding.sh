#!/bin/bash
# Exercise each README shell block, including the expected lint failure.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
awk -v dir="$work" '
    /^```shell$/ { copy=1; n++; file=dir "/" n; next }
    /^```$/ { copy=0 }
    copy { print > file }
    END { if (n != 3) exit 1 }
' README.md
grep -Fxq 'scripts/demo.sh' "$work/1"
bash -eu -o pipefail "$work/1" | tee "$work/output"
grep -Fq 'red check app S-2: every claimed test failed by assertion' "$work/output"
grep -Fq 'S-2 app: bound' "$work/output"
grep -Fq 'S-2 app: hole judge-changed [judge-changed]' "$work/output"
grep -Fq 'Strict verification exited 1' "$work/output"
test "$(grep -c '2 tests run: 2 passed' "$work/output")" = 2

cargo build --locked -p veral --target-dir target
export PATH="$PWD/target/debug:$PATH"
veral --help | grep -Fq 'detect changes to accepted scenario tests'
mkdir "$work/veral-core"
cp -R veral-core/examples "$work/veral-core/"
cd "$work"
bash -eu -o pipefail 2 > output
grep -Fq 'structure ok: 17 items' output
grep -Fq 'R-5 (approved, tier 1, verified by S-2)' output
veral read spec target/password-reset.json
status=0
bash -eu -o pipefail 3 > lint 2>&1 || status=$?
test "$status" = 1
grep -Fq '6 findings in 5 requirements and 1 adopted outcome' lint
