#!/bin/bash
# The check script. From anywhere:
#   scripts/check.sh              all gates
#   scripts/check.sh <gate>...    the named gates: format  lint  tests  deny
# Plain bash; prints what it uses; stops at the first failed gate. Build output goes to target/.
# Exit codes: 0 = every gate passed; 1 = a gate failed; 3 = the gates that ran passed but some were not asked for (a partial
# run is not a full pass).
# Setting (environment): CHECK_ADVISORY_MAX_AGE_DAYS (default 30): the largest age of the local advisory database that `deny` accepts.
set -eu -o pipefail
cd "$(dirname "$0")/.."
advisory_days=${CHECK_ADVISORY_MAX_AGE_DAYS:-30}
ALL="format lint tests deny"

step() { printf '\n== %s\n' "$1"; }
fail() { printf 'CHECK FAILED: %s\n' "$1" >&2; exit 1; }

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

gate_format() {
  cargo fmt --all --check || fail "rustfmt found differences; run: cargo fmt --all"
  echo "rustfmt: $(rustfmt --version)"
}

gate_lint() {
  cargo clippy --workspace --all-targets -- -D warnings > "$work/clippy.out" 2>&1 \
    || { tail -25 "$work/clippy.out"; fail "clippy found problems (warnings are errors)"; }
  echo "clippy: $(cargo clippy --version), no warning"
}

# Tests under nextest (parallel); fails if none ran or if any was skipped.
gate_tests() {
  out=$work/nextest.out
  cargo nextest run --workspace --no-fail-fast > "$out" 2>&1 || { tail -40 "$out"; fail "tests failed"; }
  tail -2 "$out"
  summary=$(grep -E 'Summary' "$out" | tail -1)
  run=$(echo "$summary" | sed -n 's/.* \([0-9][0-9]*\) tests\{0,1\} run.*/\1/p')
  [ -n "$run" ] && [ "$run" -gt 0 ] || fail "no tests ran (a gate must not pass by checking nothing)"
  if echo "$summary" | grep -qE '[1-9][0-9]* skipped'; then fail "tests were skipped"; fi
  echo "tests run: $run"
  scripts/check-onboarding.sh || fail "README quick start or demo failed"
  scripts/check-binder.sh || fail "draft binder scenarios failed"
}

# Licences, advisories, bans and sources, read offline from the local advisory database, which must not be older than the limit.
gate_deny() {
  db=$(find "${CARGO_HOME:-$HOME/.cargo}/advisory-dbs" -maxdepth 1 -name 'advisory-db-*' | head -1)
  [ -n "$db" ] || fail "no local advisory database (cargo deny cannot check advisories)"
  stamp=$(git -C "$db" log -1 --format=%ct)
  age=$(( ( $(date +%s) - stamp ) / 86400 ))
  printf 'advisory database: last commit %s, %s days old (limit %s)\n' "$(git -C "$db" log -1 --format=%cs)" "$age" "$advisory_days"
  [ "$age" -le "$advisory_days" ] || fail "the advisory database is $age days old (limit $advisory_days); refresh it and run again"
  cargo fetch --locked 2>&1 | tail -1
  cargo deny --offline --locked check > "$work/deny.out" 2>&1 || { tail -30 "$work/deny.out"; fail "cargo deny found problems"; }
  tail -1 "$work/deny.out"
  grep -q 'advisories ok, bans ok, licenses ok, sources ok' "$work/deny.out" || fail "cargo deny did not report all four checks ok"
}

requested=${*:-all}
[ "$requested" != all ] || requested=$ALL
ran=""
for gate in $requested; do
  case " $ALL " in *" $gate "*) ;; *) fail "unknown gate '$gate' (gates: $ALL)";; esac
  step "$gate"
  "gate_$gate"
  ran="$ran $gate"
done
if [ "$(echo $ran)" = "$(echo $ALL)" ]; then
  printf '\nCHECK PASSED\n'
else
  printf '\nGATES THAT RAN PASSED, BUT THIS WAS A PARTIAL RUN: NOT A FULL PASS (exit 3). Ran:%s\n' "$ran"
  exit 3
fi
