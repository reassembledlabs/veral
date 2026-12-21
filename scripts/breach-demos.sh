#!/bin/bash
# Breach demos: for every rule of the two crates that a test guards, make a copy of this working copy, break exactly what the rule
# checks, and show that the test named after the rule then fails. A demo that is not caught means a test that checks nothing.
#   scripts/breach-demos.sh --group <name>  one named group (see below); every demo is in exactly one group
#   scripts/breach-demos.sh --list           the groups and their demos
#   scripts/breach-demos.sh --check-groups   the union of the groups must equal the demos written in this file
#   scripts/breach-demos.sh --dry-run        reach every demo line and check its arguments; no demo runs
#   scripts/breach-demos.sh              all demos (long: use the groups)
#   scripts/breach-demos.sh <name>...    only these demos (names are the first word of each line printed)
# Nothing outside this folder's build output and a temporary folder is written. Exit 0 only if every demo was caught.
set -eEu -o pipefail
cd "$(dirname "$0")/.."
root=$PWD
work=$(mktemp -d)
caught=0
missed=0

# GNU sed takes `-i` alone; BSD sed (macOS) needs an empty suffix after it. Demo breakages use this one name for both.
sedi() { if sed --version >/dev/null 2>&1; then sed -i "$@"; else sed -i '' "$@"; fi; }

# ---- no silent end. A lost space once ended this script under `set -e` with no word.
# Every end that is meant (a result, a refusal with its message) goes through `finish`, which marks it. Any other non-zero end,
# whatever its cause, prints one line saying that the script stopped, with the last command that failed and its line.
clean_end=0
err_line=0
err_cmd=none
on_exit() {
  status=$?
  rm -rf "$work"
  if [ "$status" != 0 ] && [ "$clean_end" != 1 ]; then
    echo "breach-demos.sh: stopped before it finished (exit $status); the last command that failed was at line $err_line: $err_cmd" >&2
  fi
}
trap 'err_line=$LINENO; err_cmd=$BASH_COMMAND' ERR
trap on_exit EXIT
finish() { clean_end=1; exit "$1"; } # finish <exit code>: an end that is meant

# ---- the lines that call a demo function are checked, before any demo is selected.
# Run time: each function checks its own arguments first and ends the script with exit 2, naming the line (`--dry-run` reaches
# every line without running a demo). Text: `--check-groups` reads the lines as text (text_lines_ok below).
lines_checked=0
NAME_RE='^[a-z][a-z0-9-]*$'
TEST_RE='^(\$[A-Z]+|[a-z][a-z0-9_]*)$'
FILE_RE='^(\$[A-Z]+|[A-Za-z0-9_./-]+)$'
bad_line() { # bad_line <function> <name> <what>: the line of the call (in the main script) is named
  printf "breach-demos.sh: bad demo line %s: %s '%s': %s\n" "${BASH_LINENO[${#BASH_LINENO[@]}-2]}" "$1" "$2" "$3" >&2
  finish 2
}
shape_ok() { # shape_ok <function> <name> [<test name>]
  [[ $2 =~ $NAME_RE ]] || bad_line "$1" "$2" "the name is not letters, digits and hyphens (a name glued to the next word?)"
  if [ $# -ge 3 ]; then
    [[ $3 =~ $TEST_RE ]] || bad_line "$1" "$2" "the test name '$3' is empty or is not a test name"
  fi
}
complain() { # complain <what>: a line of the text check (n is the line number of text_lines_ok)
  printf 'breach-demos.sh --check-groups: line %s: %s\n' "$n" "$1" >&2
  bad_text=1
}
text_lines_ok() { # the demo lines of this file, read as text: each has the words its function takes
  local n=0 seen=0 bad_text=0 line kind name
  while IFS= read -r line || [ -n "$line" ]; do
    n=$((n + 1))
    case $line in
      rule_demo\ *|shell_rule_demo\ *) ;;
      *) continue;;
    esac
    seen=$((seen + 1))
    set -f; set -- $line; set +f
    kind=$1; name=${2:-}
    if ! [[ $name =~ $NAME_RE ]]; then complain "$kind: the name '$name' is not letters, digits and hyphens (a name glued to the next word?)"; continue; fi
    case $kind in
      rule_demo)
        # (a needle may go on over several lines, so a line holds at least the start of it)
        if [ $# -lt 5 ]; then complain "$kind '$name' has too few words; it takes <name> <test> <file> <needle> <replacement>"
        elif ! [[ $3 =~ $TEST_RE ]]; then complain "$kind '$name': the test name '$3' is empty or is not a test name"
        elif ! [[ $4 =~ $FILE_RE ]]; then complain "$kind '$name': '$4' is not a file name (a test name missing or doubled?)"; fi;;
      shell_rule_demo)
        if [ $# -lt 4 ]; then complain "$kind '$name' takes <name> <test> <text>; it has too few words"
        elif ! [[ $3 =~ $TEST_RE ]]; then complain "$kind '$name': the test name '$3' is empty or is not a test name"; fi;;
    esac
  done < "$root/scripts/breach-demos.sh"
  [ "$seen" -gt 0 ] || { n=0; complain "no demo line was found: this check read nothing"; }
  [ "$bad_text" = 0 ] || finish 2
  printf 'the %s demo lines of the script have the words their functions take\n' "$seen"
}

# ---- groups: every demo is in exactly one group.
#   scripts/breach-demos.sh --group <name>   the demos of one group
#   scripts/breach-demos.sh --list           the groups and their demos
#   scripts/breach-demos.sh --check-groups   the union of the groups must equal the demos written in this file (counts shown)
GROUP_NAMES="core-1 core-2 core-3 core-4 core-5 core-6 core-7 core-8 core-9 verify-1 verify-2 verify-3 verify-4 verify-5 verify-6 verify-7 verify-8 verify-9 verify-10 verify-11 verify-12 verify-13 verify-14 verify-15 verify-16 verify-17 verify-18 verify-19"
group_members() {
  case $1 in
    core-1) echo "core-unknown-field core-unknown-term core-bad-id core-bad-id-duplicate core-rule-failed core-unknown-value core-missing-field";;
    core-2) echo "core-missing-one-or-more core-repeated-field core-unknown-class core-syntax-tab core-syntax-indent core-syntax-header";;
    core-3) echo "core-pattern-anchor core-pattern-alone core-zero-items core-suggest-one-candidate core-fault-keeps-finished-block core-word-columns-in-characters core-id-marks-in-characters";;
    core-4) echo "core-roundtrip-join core-fixture-missing core-enum-value-mapping core-id-one-word core-mapping-quoted core-other-whitespace core-depth-12 core-bom core-continued-span core-continued-span-term core-lexer-fault-dropped core-cut-field core-mark-once core-pattern-slashes core-quote-differs core-rule-empty core-rule-empty-form core-field-named-if core-rule-removed core-rule-slot-unchecked core-rule-empty-count core-rule-second-span";;
    core-5) echo "core-comment-depth core-comment-dropped core-pass-checked core-pass-count core-slot-forbidden core-slot-needed core-slot-at-least core-slot-missing-line core-slot-optional core-slot-range core-slot-not-in-group core-slot-group-twice core-referenced-missing core-referenced-escape core-referenced-not-a-reference core-referenced-other-class core-referenced-form core-show-order core-show-then core-show-verifiers core-slot-by-field-missing core-slot-by-not-enum core-slot-group-unknown core-slot-value-unknown core-slot-line-twice core-slot-name-keyword core-slot-none-alone core-slot-at-least-digits core-referenced-condition-value core-referenced-escape-field core-referenced-class core-show-shape";;
    core-6) echo "core-slot-by-required core-slot-line-slot-twice core-slot-range-lower core-slot-range-huge core-slot-table-class core-referenced-field-g core-referenced-condition-field core-slot-name-must-be-name core-at-least-three-words core-slot-empty-name core-slots-header-colon core-slots-header-words core-slots-header-by core-slots-no-continuation core-target-shape core-orphan-scenario core-d0-gate core-referrers-class core-referrers-field core-referrers-unfinished core-slot-no-by-line core-slot-by-value-no-line core-show-marks core-show-nothing";;
    core-7) echo "core-served-no-escape core-gate-fail core-gate-when-field core-gate-ref-unknown core-gate-ref-not-reference core-gate-target-unknown core-gate-target-not-enum core-gate-target-value core-gate-eighth-word core-placeholder-marker core-placeholder-found core-summary-static core-summary-zeros core-summary-rank-block core-rank-by-mark core-rank-require-subset core-rank-twice-decl core-rank-value-unknown core-rank-parse-keyword core-rank-allow core-rank-required core-rank-twice core-rank-unknown-id core-rank-tier-twice core-rank-order core-rank-number core-rank-second-block core-rank-undeclared core-show-provisional core-show-adopted-wins";;
    core-8) echo "core-gate-condition-value core-gate-condition-false core-gate-target-mark core-gate-truncated core-by-enum-class core-by-enum-field core-by-enum-not-enum core-rank-by-enum-error core-summary-twice core-summary-words core-rank-words core-class-by-field core-rank-colon core-rank-values-empty core-rank-allow-empty core-gate-tail core-escape-tail core-not-placeholder-dispatch core-rank-digits core-rank-first-block core-show-require core-tier-id-mark";;
    core-9) echo "core-emit-clears-old-file core-emit-outside-folder core-emit-spec-needed core-emit-spec-one-word core-emit-out-required core-emit-out-is-input core-emit-out-not-a-spec core-emit-refusal-clears-out core-lint-nothing core-emit-spec-underscore core-emit-unhashed core-emit-reference-sorted core-emit-rank-sorted core-unhashed-twice";;
    verify-1) echo "verify-format-major verify-hash-scheme verify-gate-extra verify-shape-class verify-shape-status verify-run-record-field verify-lock-field verify-lock-duplicate verify-approval-field verify-event-field verify-evidence-kind verify-event-order verify-event-subject verify-event-property verify-event-claim-empty verify-event-key-empty verify-event-red-kind";;
    verify-2) echo "verify-event-checks-first verify-config-through-emit verify-config-hash verify-config-roots verify-config-field verify-results-inside verify-results-outside verify-record-outside verify-ignore-list verify-symlink-outside verify-symlink-prefix verify-config-results-read verify-ignore-covers verify-folder-absolute verify-dot-ignore verify-resolve-folder";;
    verify-3) echo "verify-path-escape verify-exit-code verify-tolerate-unknown verify-natural-order verify-test-ids-sorted verify-lock-extra-key verify-event-claim verify-event-append verify-implements-field verify-event-kind verify-accept-guard verify-event-newline verify-lock-row-red-kind verify-config-file-name verify-config-spec-files verify-usage verify-unknown-kind verify-no-root";;
    verify-4) echo "verifyc-job-name verifyc-job-length verifyc-job-chars verifyc-empty-command verifyc-spec-of-root verifyc-record-exists verifyc-delete-results verifyc-delete-covers verifyc-delete-link verifyc-moved verifyc-nextest-profile verifyc-record-sort verifyc-record-sort-bytes";;
    verify-5) echo "verifyc-result-missing verifyc-result-regular verifyc-result-folder-empty verifyc-no-claimed verifyc-silent-fail verifyc-unclaimed-list verifyc-fsw-new verifyc-fsw-temporary verify-lock-temporary verify-event-run-ids-read verify-event-run-ids-write verifyc-stubs-keep verifyc-stubs-folder verifyc-stubs-spec";;
    verify-6) echo "verifyc-retry verifyc-skip-reason verifyc-adapter-lookup verifyc-stub-text verifyc-stub-no-then verifyc-stub-linebreak verifyc-stub-ids-copy verifyc-token verifyc-marker verifyc-then-number verifyc-single-two verifyc-single-mutant verifyc-single-unknown verifyc-is-red verifyc-red-order";;
    verify-7) echo "verifyc-xml-close verifyc-xml-depth verifyc-xml-root verifyc-xml-outside-text verifyc-xml-attr verifyc-xml-utf8 verifyc-xml-name verifyc-stubs-dup verifyc-harness-dup verifyc-harness-newline verifyc-harness-link verifyc-claim-header";;
    verify-8) echo "verifyc-assert-empty verifyc-assert-sides verifyc-assert-right verifyc-assert-custom verifyc-assert-file verifyc-assert-folder verifyc-assert-first verifyc-assert-failure-only verifyc-assert-header";;
    verify-9) echo "verifyd-by-spaces verifyd-no-git verifyd-planted-kept verifyd-own-removed";;
    verify-10) echo "verifyd-red-kind verifyd-red-extra verifyd-red-missing verifyd-accept-stub verifyd-accept-tree verifyd-accept-judge verifyd-accept-passed verifyd-accept-none-passed verifyd-approval";;
    verify-11) echo "verifyd-names-extra verifyd-names-missing verifyd-names-lines verifyd-red-tdd-record verifyd-red-record-other verifyd-red-check verifyd-red-tree verifyd-harness-file verifyd-harness-pin verifyd-harness-tests verifyd-event-latest";;
    verify-12) echo "verifyd-guard-live verifyd-guard-unreadable verifyd-guard-clearing verifyd-guard-note verifyd-cut-line-read verifyd-cut-line-append verifyd-backs-pin verifyd-backs-file verifyd-backs-harness verifyd-backs-root verifyd-backs-spec";;
    verify-13) echo "verifyd-backs-requirements verifyd-backs-terms verifyd-backs-test-ids verifyd-backs-red-kind verifyd-backs-accepted-by verifyd-reason-no-file verifyd-reason-unaccepted verifyd-reason-stub verifyd-reason-stale-scenario verifyd-reason-stale-terms verifyd-reason-judge-extra";;
    verify-14) echo "verifyd-reason-judge-file verifyd-reason-harness-root verifyd-reason-harness-spec verifyd-reason-failing verifyd-reason-skipped verifyd-reason-not-run verifyd-reason-undecided verifyd-reason-order verifyd-reason-unproven verifyd-waived-hash verifyd-waived-all";;
    verify-15) echo "verifyd-draft verifyd-records-tree verifyd-exit-strict verifyd-exit-findings verifyd-orphan-row verifyd-orphan-stray verifyd-test-twice verifyd-ignore-in-file verifyd-header-mismatch verifyd-unknown-scenario verifyd-two-files";;
    verify-16) echo "verifyd-already-there verifyd-approval-empty verifyd-approval-space verifyd-waiver-first verifyd-red-file-hash verifyd-red-file-absent verifyd-repo-needed verifyd-backs-no-ids verifyd-misnamed verifyd-event-digests";;
    verify-17) echo "verifyd-event-accepted-by verifyd-git-hooks verifyd-git-path verifyd-opt-twice verifyd-opt-value verifyd-opt-unknown verifyd-lock-folder verifyd-no-accepted verifyd-tdd-commit verifyd-scenario-gone verifyd-harness-terms";;
    verify-18) echo "verifyd-seed-harness-hash verifyd-seed-stale-req verifyd-judge-verify verifyd-judge-run verifyd-proc-own verifyd-proc-init verifyd-proc-error verifyd-commit-name verifyd-commit-absent";;
    verify-19) echo "verifyd-no-prune verifyd-run-words verifyd-by-accept verifyd-by-harness verifyd-keeps-records verifyd-keeps-config verifyd-keeps-locks verifyd-keeps-git verifyd-lock-name-case verifyd-same-object verifyd-told-apart verifyd-searched";;
    *) return 1;;
  esac
}
# the demo names as written in this file
written_names() {
  grep -E '^(rule_demo|shell_rule_demo) ' "$root/scripts/breach-demos.sh" | awk '{print $2}' | sort
}
dry=0
case "${1:-}" in
  --list) for g in $GROUP_NAMES; do printf '%s: %s\n' "$g" "$(group_members "$g")"; done; exit 0;;
  --check-groups)
    text_lines_ok
    in_groups=$(for g in $GROUP_NAMES; do group_members "$g" | tr ' ' '\n'; done | sort)
    written=$(written_names)
    printf 'demos in the groups: %s; demos written in the script: %s\n' "$(printf '%s\n' "$in_groups" | wc -l | tr -d ' ')" "$(printf '%s\n' "$written" | wc -l | tr -d ' ')"
    dup=$(printf '%s\n' "$in_groups" | uniq -d)
    [ -z "$dup" ] || { echo "in more than one group: $dup"; finish 1; }
    [ "$in_groups" = "$written" ] || { echo "the groups and the script differ:"; diff <(printf '%s\n' "$in_groups") <(printf '%s\n' "$written"); finish 1; }
    echo "the groups are exactly the demos of the script, each in one group"; exit 0;;
  --group)
    members=$(group_members "${2:-}") || { echo "unknown group '${2:-}'; groups: $GROUP_NAMES" >&2; finish 2; }
    # a group that selects nothing must not turn into "every demo" (set -- with no words leaves no selection) or into none
    [ -n "$members" ] || { echo "the group '${2:-}' selects no demo: it has no member (--list shows the groups)" >&2; finish 2; }
    set -- $members;;
  --dry-run) # every demo line is reached and its arguments are checked; no demo is selected, so none runs
    dry=1; shift;;
esac
only=" $* "
[ "$dry" = 0 ] || only=" dry run: no demo is selected "
# A run must not pass by running nothing: a name that is not a demo of this file is an error here, and a run in which no demo ran
# at all fails at the end, whatever the selection (all demos, a group, or names).
known=$(written_names)
for name in "$@"; do
  printf '%s\n' "$known" | grep -qx -- "$name" || { echo "unknown demo '$name': no demo of this name is written in scripts/breach-demos.sh (--list shows the groups)" >&2; finish 2; }
done

fresh() { # fresh <name>: a copy of the tracked and unignored files, in $work/<name>
  dir=$work/$1
  mkdir -p "$dir"
  # a path that git lists but that is deleted from the disk is left out (tar would stop at it)
  git ls-files --cached --others --exclude-standard -z | while IFS= read -r -d '' file; do
    if [ -e "$file" ] || [ -L "$file" ]; then printf '%s\0' "$file"; fi
  done | tar --null -T - -cf - | tar -xf - -C "$dir"
  # a repository of its own (in the temporary copy only): shell breakages are checked for a diff
  (cd "$dir" && git init -q -b main && git add -A \
    && git -c user.name=demo -c user.email=demo@example.test -c commit.gpgsign=false commit -q -m "copy for a breach demo")
  echo "$dir"
}

# rule_demo <name> <failing test> <file> <the code to break> <what to put instead>
# A rule is broken in a copy of the source (one replacement, which must apply); the tests of the copy are run and must FAIL,
# naming the test that guards the rule.
# A test that nextest ended for running past its time (.config/nextest.toml) counts as failed: its line says TIMEOUT.
# RULE_SCOPE narrows the tests that are run in the copy: the veral-core demos run veral-core + veral, the veral-verify demos only veral-verify.
RULE_SCOPE="-p veral-core -p veral"
check_rule() { # check_rule <name> <want> <dir>: run the tests of the broken copy and require the named test to fail
  name=$1; want=$2; dir=$3
  set +e
  # One build folder for all the rule demos: each copy is in its own folder, so its own crate is built again, but the crates
  # it depends on are built once (a copy's test programs are named by its path, so one demo never runs another's).
  # shellcheck disable=SC2086
  out=$(cd "$dir" && env CARGO_TARGET_DIR="$work/target-rules" cargo nextest run $RULE_SCOPE --no-fail-fast 2>&1)
  status=$?
  set -e
  # grep reads all its input (no -q): under pipefail, an early exit of grep -q kills the writer with SIGPIPE (141), and a catch
  # would read as a miss
  if [ "$status" != 0 ] && printf '%s' "$out" | grep -E '^ +(FAIL|TIMEOUT) ' | grep -cF -- "$want" >/dev/null; then
    printf 'DEMO %-24s FAILED as expected: %s\n' "$name" "$(printf '%s' "$out" | grep -E '^ +(FAIL|TIMEOUT) ' | grep -F -- "$want" | head -1 | sed 's/^ *//' | cut -c1-150)"
    # which assertion failed: the last panic line of the named test, and the line after it (the last, because a test may catch a
    # panic of its own before the one that fails it), so that a demo caught by another assertion than the one it is meant to
    # break can be seen
    printf '%s\n' "$out" | awk -v want="$want" '/^ +(FAIL|TIMEOUT) /{ if (inside && last != "" && !done) { print last; print nxt; done = 1 } inside = index($0, want) > 0; last = ""; next } inside && /panicked at/ { last = "    assertion: " $0; if ((getline nxt) > 0) nxt = "      " nxt } END { if (inside && last != "" && !done) { print last; print nxt } }' | cut -c1-230 || true
    caught=$((caught + 1))
  else
    printf 'DEMO %-24s NOT CAUGHT (exit %s; wanted a failing test named "%s")\n' "$name" "$status" "$want"
    # a copy that does not compile is not a catch: no test ran, so none can have failed
    if printf '%s\n' "$out" | grep -qE 'could not compile|^error(\[E[0-9]+\])?:'; then
      echo "    the copy did not compile: the breakage is a build error, so no test of the rule ran"
    fi
    # a pipe that finds nothing must not end the script under set -e
    printf '%s\n' "$out" | grep -E '^ +(FAIL|TIMEOUT) |^error' | sort -u | head -30 || true
    missed=$((missed + 1))
  fi
  rm -rf "$dir"
}
rule_demo() {
  [ $# -eq 5 ] || bad_line rule_demo "${1:-}" "has $# words, it takes <name> <failing test> <file> <the code to break> <what to put instead> (a lost space between two of them is the usual cause)"
  shape_ok rule_demo "$1" "$2"
  [ -n "$3" ] || bad_line rule_demo "$1" "the file is empty"
  lines_checked=$((lines_checked + 1))
  name=$1; want=$2; file=$3; needle=$4; replacement=$5
  [ "$only" = "  " ] || case "$only" in *" $name "*) ;; *) return 0;; esac
  dir=$(fresh "$name")
  (cd "$dir" && FILE=$file NEEDLE=$needle REPLACEMENT=$replacement python3 -c '
import os
p = os.environ["FILE"]; s = open(p).read(); n = os.environ["NEEDLE"]
s2 = s.replace(n, os.environ["REPLACEMENT"], 1)
assert s2 != s, "the breakage did not apply"
open(p, "w").write(s2)')
  check_rule "$name" "$want" "$dir"
}
# shell_rule_demo <name> <failing test> <shell code that breaks the copy, run in the copy>: like rule_demo, for a breakage of
# more than one replacement (the code must change something; the copy is checked for a diff)
shell_rule_demo() {
  [ $# -eq 3 ] || bad_line shell_rule_demo "${1:-}" "has $# words, it takes <name> <failing test> <shell code that breaks the copy>"
  shape_ok shell_rule_demo "$1" "$2"
  [ -n "$3" ] || bad_line shell_rule_demo "$1" "the code that breaks the copy is empty"
  lines_checked=$((lines_checked + 1))
  name=$1; want=$2; breakage=$3
  [ "$only" = "  " ] || case "$only" in *" $name "*) ;; *) return 0;; esac
  dir=$(fresh "$name")
  (cd "$dir" && eval "$breakage" && ! git diff --quiet) || { echo "the breakage of $name did not apply"; finish 2; }
  check_rule "$name" "$want" "$dir"
}

# veral-core: each check of `veral check` is turned off in a copy of the source, and the test named after it must fail. The
# replacements leave no compiler warning (the crate denies warnings), so a copy that does not compile is not a catch.
RULE_SCOPE="-p veral-core -p veral"
rule_demo core-unknown-field unknown_field_is_reported_with_place_and_suggestion veral-core/src/check.rs 'return vec![wording::unknown_field(file, class, name)];' 'return Vec::new();'
rule_demo core-unknown-term unknown_term_is_reported_with_the_terms_defined veral-core/src/check.rs '.is_none() =>' '.is_none() && false =>'
rule_demo core-bad-id bad_id_is_reported_for_an_id_off_the_pattern veral-core/src/check.rs 'if !matches {' 'if !matches && false {'
rule_demo core-bad-id-duplicate bad_id_is_reported_for_a_duplicate_id veral-core/src/check.rs 'if first == (file, block.header.line) {' 'if first == first {'
rule_demo core-rule-failed a_plain_rule_that_wants_a_field_to_have_a_line_says_so veral-core/src/check.rs '(Presence::NotEmpty, false) => format!(' '(Presence::NotEmpty, false) if false => format!('
rule_demo core-unknown-value unknown_value_is_reported_with_the_list_and_a_suggestion veral-core/src/check.rs '.any(|value| value.text == line.value.text) =>' '.any(|value| value.text == line.value.text) && false =>'
rule_demo core-missing-field missing_field_is_reported_for_a_required_field veral-core/src/check.rs '.filter(|field| field.mark.is_required() && field.name.text != "id")' '.filter(|field| field.mark.is_required() && field.name.text != "id" && false)'
rule_demo core-missing-one-or-more missing_field_is_reported_for_an_absent_one_or_more_field veral-core/src/check.rs '.filter(|field| field.mark.is_required() && field.name.text != "id")' '.filter(|field| field.mark.is_required() && field.mark != Mark::OneOrMore && field.name.text != "id")'
rule_demo core-repeated-field repeated_field_is_reported_for_a_field_without_many veral-core/src/check.rs 'if *seen > 1 && !field.mark.allows_many() {' 'if *seen > 1 && !field.mark.allows_many() && false {'
rule_demo core-unknown-class unknown_class_is_reported_for_a_header_naming_no_class veral-core/src/check.rs 'return vec![wording::unknown_class(file, context.schema, &block.class)];' 'return Vec::new();'
rule_demo core-syntax-tab syntax_is_reported_for_a_tab veral-core/src/lexer.rs 'c.is_whitespace() && c' 'c.is_whitespace() && c != 9u8 as char && c'
rule_demo core-syntax-indent syntax_is_reported_for_an_indent_that_is_not_0_4_or_8_spaces veral-core/src/lexer.rs '4 => Some(LineKind::Field),' '2 | 4 => Some(LineKind::Field),'
rule_demo core-syntax-header syntax_is_reported_for_a_header_without_an_id veral-core/src/data.rs 'if rest.is_empty() {' 'if rest.is_empty() && false {'
# the pattern anchor, the zero-items exit, the one-candidate rule, finished blocks, characters
rule_demo core-pattern-anchor an_id_pattern_matches_the_whole_id_and_not_a_part_of_it veral-core/src/schema.rs 'format!("^(?:{source})$")' 'format!("{source}")'
rule_demo core-pattern-alone a_pattern_with_an_unbalanced_parenthesis_is_not_read_so_it_cannot_loosen_the_anchor veral-core/src/schema.rs 'Regex::new(source).ok()?;' 'Regex::new("").ok()?;'
rule_demo core-zero-items exit_2_when_the_data_files_hold_no_item_because_a_check_of_nothing_is_not_a_pass veral-core/src/command.rs 'if checked.files.iter().all(|data| data.blocks.is_empty()) {' 'if checked.files.iter().all(|data| data.blocks.is_empty()) && false {'
rule_demo core-suggest-one-candidate a_suggestion_is_offered_only_when_exactly_one_name_is_within_distance_2 veral-core/src/suggest.rs '[only] => Some(format!("Did you mean `{only}`?")),' '[only, ..] => Some(format!("Did you mean `{only}`?")),'
rule_demo core-fault-keeps-finished-block a_syntax_fault_on_a_new_block_leaves_the_finished_block_before_it_checked veral-core/src/data.rs 'fault.is_some() && !fault_opens_block;' 'fault.is_some() && (!fault_opens_block || true);'
rule_demo core-word-columns-in-characters the_column_of_a_word_after_a_multi_byte_word_in_a_rule_counts_characters veral-core/src/schema_parser.rs 'let len = piece.chars().count();' 'let len = piece.len();'
rule_demo core-id-marks-in-characters columns_and_marks_count_characters_not_bytes_in_an_id veral-core/src/lexer.rs 'self.span_at(self.col_of_suffix(suffix), suffix.chars().count())' 'self.span_at(self.col_of_suffix(suffix), suffix.len())'
# the round trip, a production without its fixture, step-2 mappings, four changes of the grammar
rule_demo core-roundtrip-join parse_then_print_then_parse_gives_the_same_data_model_for_each_seed veral-core/src/data.rs 'text: joined.join(" "),' 'text: joined.join(""),'
shell_rule_demo core-fixture-missing every_production_has_its_conformance_fixtures 'rm veral-core/tests/fixtures/grammar/Mark.invalid.veral'
rule_demo core-enum-value-mapping every_invalid_fixture_is_refused_with_its_productions_message veral-core/src/schema_parser.rs "|| c == '-')" "|| c == '-' || c == '\$')"
rule_demo core-id-one-word every_invalid_fixture_is_refused_with_its_productions_message veral-core/src/data.rs 'if !extra.is_empty() {' 'if !extra.is_empty() && false {'
rule_demo core-mapping-quoted every_production_is_quoted_by_a_parser_function_named_after_it veral-core/src/schema_parser.rs "/// \`Mark ::= '?' | '*' | '+'\`:" '/// `Mark`:'
rule_demo core-other-whitespace only_the_space_separates_so_any_other_whitespace_character_is_a_syntax_fault_like_a_tab veral-core/src/lexer.rs 'c.is_whitespace() && c' 'c.is_whitespace() && false && c'
rule_demo core-depth-12 every_invalid_fixture_is_refused_with_its_productions_message veral-core/src/lexer.rs '8 => Some(LineKind::Continuation),' '8 | 12 => Some(LineKind::Continuation),'
rule_demo core-bom a_leading_byte_order_mark_is_skipped_silently veral-core/src/span.rs '.unwrap_or(text);' '.map(|_| text).unwrap_or(text);'
rule_demo core-continued-span a_continued_value_is_marked_on_every_line_it_covers veral-core/src/check.rs 'enumeration, &line.value).with_more(&line.continued)' 'enumeration, &line.value).with_more(&[])'
# the second site of the continued-value marking, the lexer fault, the cut field, the mark, the pattern
rule_demo core-continued-span-term an_unknown_term_in_a_continued_value_is_marked_on_every_line_it_covers veral-core/src/check.rs 'target, &line.value).with_more(&line.continued)' 'target, &line.value).with_more(&[])'
rule_demo core-lexer-fault-dropped a_lexer_fault_is_always_reported_and_a_value_it_cut_off_is_not_called_missing veral-core/src/data.rs 'faults.push(lexer_fault);' 'let _ = lexer_fault;'
rule_demo core-cut-field a_lexer_fault_is_always_reported_and_a_value_it_cut_off_is_not_called_missing veral-core/src/data.rs 'if cut && cursor.peek().is_none() {' 'if false && cut && cursor.peek().is_none() {'
rule_demo core-mark-once every_invalid_fixture_is_refused_with_its_productions_message veral-core/src/schema_parser.rs "if name.ends_with(['?', '*', '+']) {" "if false && name.ends_with(['?', '*', '+']) {"
rule_demo core-pattern-slashes every_invalid_fixture_is_refused_with_its_productions_message veral-core/src/schema_parser.rs '.filter(|inner| !inner.is_empty())' '.filter(|_| true)'
rule_demo core-quote-differs every_production_is_quoted_by_a_parser_function_named_after_it veral-core/src/schema_parser.rs "/// \`Pattern ::= '/' Char+ '/'\`" "/// \`Pattern ::= Char+\`"
# the rule form `then g empty`: the check of the empty form, its place in the grammar, the keyword-named
# field that the positional grammar allows, and a rule of the schema that has no invalid file
rule_demo core-rule-empty a_rule_that_wants_a_field_empty_says_so_and_asks_for_the_line_to_go veral-core/src/check.rs '(Presence::Empty, true) => format!(' '(Presence::Empty, true) if false => format!('
rule_demo core-rule-empty-form every_valid_fixture_parses veral-core/src/schema_parser.rs '"empty" => (Ending::Presence(Presence::Empty), "empty", RULE_HEAD.len() + 1),' '"empty" if false => (Ending::Presence(Presence::Empty), "empty", RULE_HEAD.len() + 1),'
rule_demo core-field-named-if a_field_named_if_works_in_the_declaration_the_data_and_a_rule veral-core/src/schema_parser.rs 'RuleWord::Field => is_name(&word.text),' 'RuleWord::Field => is_name(&word.text) && word.text != "if",'
shell_rule_demo core-rule-removed each_line_of_the_slot_table_has_an_invalid_file_that_fails_on_exactly_that_line "sedi -e '/^    unwanted    if\$/d' veral-core/tests/fixtures/schema.veral"
# the same test, reached by the other way: the slot lines and the schema agree, but one slot is no longer forbidden
rule_demo core-rule-slot-unchecked each_line_of_the_slot_table_has_an_invalid_file_that_fails_on_exactly_that_line veral-core/src/check.rs '.filter(|slot| !kept.contains(slot))' '.filter(|slot| !kept.contains(slot) && **slot != "while")'
rule_demo core-rule-empty-count each_syntax_sentence_of_the_schema_parser_is_said_at_its_place veral-core/src/schema_parser.rs '(Ending::Presence(Presence::Empty), "empty", RULE_HEAD.len() + 1),' '(Ending::Presence(Presence::Empty), "empty", RULE_HEAD.len() + 2),'
rule_demo core-rule-second-span a_rule_that_wants_a_field_empty_says_so_and_asks_for_the_line_to_go veral-core/src/check.rs '.with_more(&offending)' '.with_more(&offending[..0])'

# whole-line comments, the pass message, the slot table, the referenced-by rule and `veral show`.
rule_demo core-comment-depth a_hash_inside_a_value_or_at_depth_8_stays_text veral-core/src/lexer.rs 'kind != LineKind::Continuation && content.starts_with' 'kind == kind && content.starts_with'
rule_demo core-comment-dropped a_whole_line_comment_at_depth_0_or_4_is_ignored veral-core/src/lexer.rs 'if comment(kind, content) {' 'if false && comment(kind, content) {'
rule_demo core-pass-checked the_checked_list_names_only_what_the_schema_ran veral-core/src/report.rs 'parts.push("references resolve".to_string());' 'parts.push("references resolved".to_string());'
rule_demo core-pass-count the_pass_message_says_what_was_checked_and_what_was_not veral-core/src/report.rs '(schema.slot_tables.len(), "slot table"),' '(schema.slot_tables.len() + 1, "slot table"),'
rule_demo core-slot-forbidden a_slot_table_forbids_the_slots_a_line_does_not_list veral-core/src/check.rs '.filter(|slot| !kept.contains(slot))' '.filter(|slot| !kept.contains(slot) && false)'
rule_demo core-slot-needed a_slot_table_needs_the_slots_a_line_lists veral-core/src/check.rs '.map(|slot| self.needs(slot))' '.map(|slot| self.needs(slot)).filter(|_| false)'
rule_demo core-slot-at-least at_least_k_counts_the_slots_that_have_a_line veral-core/src/check.rs 'if present >= count {' 'if present + 1 >= count {'
rule_demo core-slot-missing-line each_static_check_of_a_slot_table_has_its_message veral-core/src/schema_validate.rs 'if !table.lines.iter().any(|line| line.value.text == value.text) {' 'if false && !table.lines.iter().any(|line| line.value.text == value.text) {'
rule_demo core-slot-optional each_static_check_of_a_slot_table_has_its_message veral-core/src/schema_validate.rs 'Some(field) if field.mark != Mark::Optional => {' 'Some(field) if field.mark != Mark::Optional && false => {'
rule_demo core-slot-range each_static_check_of_a_slot_table_has_its_message veral-core/src/schema_validate.rs 'if *count < 1 || *count > size => {' 'if *count < 1 => {'
rule_demo core-slot-not-in-group each_static_check_of_a_slot_table_has_its_message veral-core/src/schema_validate.rs '.filter(|slot| !members.contains(&slot.text.as_str()))' '.filter(|_| false)'
rule_demo core-slot-group-twice each_static_check_of_a_slot_table_has_its_message veral-core/src/schema_validate.rs 'if !seen.insert(slot.text.as_str()) {' 'if false && !seen.insert(slot.text.as_str()) {'
rule_demo core-referenced-missing a_goal_that_is_done_needs_a_task_that_serves_it_or_a_reason veral-core/src/check.rs 'if excused || referrers.contains(&block.id.text) {' 'if excused || (referrers.contains(&block.id.text) && false) {'
rule_demo core-referenced-escape a_goal_that_is_done_needs_a_task_that_serves_it_or_a_reason veral-core/src/check.rs '.any(|line| line.name.text == escape.text)' '.any(|line| line.name.text == escape.text && false)'
rule_demo core-referenced-not-a-reference each_static_check_of_a_referenced_rule_has_its_message veral-core/src/schema_validate.rs 'Some(field) if field.ty.text != class.name.text => {' 'Some(field) if false && field.ty.text != class.name.text => {'
rule_demo core-referenced-other-class each_static_check_of_a_referenced_rule_has_its_message veral-core/src/schema_validate.rs 'None => faults.push(wording::unknown_class(file, schema, &rule.other_class)),' 'None => {}'
rule_demo core-referenced-form a_referenced_rule_reads_into_its_model veral-core/src/schema_parser.rs '"by" if sixth == "referenced" => {' '"by" if sixth == "referenced" && false => {'
rule_demo core-slot-by-field-missing each_static_check_of_a_slot_table_has_its_message veral-core/src/schema_validate.rs 'faults.push(wording::unknown_field(file, class, &table.by_field));' 'let _ = wording::unknown_field(file, class, &table.by_field);'
rule_demo core-slot-by-not-enum each_static_check_of_a_slot_table_has_its_message veral-core/src/schema_validate.rs 'if let Some(TypeKind::Enum(enumeration)) = schema.kind_of(&field.ty.text) {' 'if let Some(TypeKind::Enum(enumeration)) = schema.kind_of(&field.ty.text).filter(|_| false) {'
rule_demo core-slot-group-unknown each_static_check_of_a_slot_table_has_its_message veral-core/src/schema_validate.rs 'None => faults.push(wording::unknown_field(file, class, slot)),' 'None => {}'
rule_demo core-slot-value-unknown each_static_check_of_a_slot_table_has_its_message veral-core/src/schema_validate.rs 'faults.push(wording::unknown_value(file, e, &line.value));' 'let _ = wording::unknown_value(file, e, &line.value);'
rule_demo core-slot-line-twice each_static_check_of_a_slot_table_has_its_message veral-core/src/schema_validate.rs '} else if !seen.insert(line.value.text.as_str()) {' '} else if false && !seen.insert(line.value.text.as_str()) {'
rule_demo core-slot-name-keyword a_slot_name_cannot_be_none_or_at_and_at_least_needs_a_number veral-core/src/schema_parser.rs '} else if text == "none" || text == "at" {' '} else if false {'
rule_demo core-slot-none-alone a_slot_name_cannot_be_none_or_at_and_at_least_needs_a_number veral-core/src/schema_parser.rs '[first, extra, ..] if first.text == "none" => {' '[first, extra, ..] if first.text == "none" && false => {'
rule_demo core-slot-at-least-digits a_slot_name_cannot_be_none_or_at_and_at_least_needs_a_number veral-core/src/schema_parser.rs '&& number.text.chars().all(|c| c.is_ascii_digit())' '&& true'
rule_demo core-referenced-condition-value each_static_check_of_a_referenced_rule_has_its_message veral-core/src/schema_validate.rs '(!known).then(|| wording::unknown_value(file, enumeration, value))' '(!known && false).then(|| wording::unknown_value(file, enumeration, value))'
rule_demo core-referenced-escape-field each_static_check_of_a_referenced_rule_has_its_message veral-core/src/schema_validate.rs '[Some(&rule.when_field), rule.escape_field.as_ref()]' '[Some(&rule.when_field)]'
rule_demo core-referenced-class each_static_check_of_a_referenced_rule_has_its_message veral-core/src/schema_validate.rs 'return vec![wording::unknown_class(file, schema, &rule.class)]; // the rules own class' 'return Vec::new(); // the rules own class'
rule_demo core-show-shape show_needs_a_schema_that_has_requirements veral-core/src/show.rs 'system_class(schema).ok_or_else(|| shape("show"))?;' 'system_class(schema).unwrap_or("");'
rule_demo core-show-order show_puts_the_clauses_in_ears_order_and_files_in_the_order_given veral-core/src/show.rs '("where", "where"),' '("when", "when"),'
rule_demo core-show-then show_prints_each_requirement_as_one_ears_sentence_in_file_order veral-core/src/show.rs '", then "' '", "'
rule_demo core-show-verifiers show_prints_each_requirement_as_one_ears_sentence_in_file_order veral-core/src/show.rs 'line.name.text == "verifies" && line.value.text == id' 'line.name.text == "verifies" && (line.value.text == id || true)'

# one demo for each refusal check of the slot table, the referenced rule and `veral show` that had none.
rule_demo core-slot-by-required the_slot_table_needs_a_single_by_field_one_listing_of_each_slot_and_a_range_for_any_number veral-core/src/schema_validate.rs '&& field.mark != Mark::One' '&& field.mark != Mark::One && false'
rule_demo core-slot-line-slot-twice the_slot_table_needs_a_single_by_field_one_listing_of_each_slot_and_a_range_for_any_number veral-core/src/schema_validate.rs '.filter(|slot| !seen.insert(slot.text.as_str()))' '.filter(|slot| !seen.insert(slot.text.as_str()) && false)'
rule_demo core-slot-range-lower each_static_check_of_a_slot_table_has_its_message veral-core/src/schema_validate.rs 'if *count < 1 || *count > size => {' 'if *count > size => {'
rule_demo core-slot-range-huge the_slot_table_needs_a_single_by_field_one_listing_of_each_slot_and_a_range_for_any_number veral-core/src/schema_parser.rs '.unwrap_or(usize::MAX)' '.unwrap_or(1)'
rule_demo core-slot-table-class each_static_check_of_a_slot_table_has_its_message veral-core/src/schema_validate.rs 'return vec![wording::unknown_class(file, schema, &table.class)];' 'return Vec::new();'
rule_demo core-referenced-field-g each_static_check_of_a_referenced_rule_has_its_message veral-core/src/schema_validate.rs 'None => faults.push(wording::unknown_field(file, other, &rule.other_field)),' 'None => {}'
rule_demo core-referenced-condition-field a_referenced_rule_needs_its_condition_field veral-core/src/schema_validate.rs '[Some(&rule.when_field), rule.escape_field.as_ref()]' '[None, rule.escape_field.as_ref()]'
rule_demo core-slot-name-must-be-name the_slots_header_and_lines_have_their_syntax_faults veral-core/src/schema_parser.rs '.find(|word| !is_slot_name(&word.text))' '.find(|word| !is_slot_name(&word.text) && false)'
rule_demo core-at-least-three-words the_slots_header_and_lines_have_their_syntax_faults veral-core/src/schema_parser.rs 'if let [at, least, number] = words' 'if let [at, least, number, ..] = words'
rule_demo core-slot-empty-name the_slots_header_and_lines_have_their_syntax_faults veral-core/src/schema_parser.rs 'let sentence = if text.is_empty() {' 'let sentence = if false && text.is_empty() {'
rule_demo core-slots-header-colon the_slots_header_and_lines_have_their_syntax_faults veral-core/src/schema_parser.rs "let Some((head, group)) = rest.split_once(':') else {" "let Some((head, group)) = rest.split_once(':').or(Some((rest, \"\"))) else {"
rule_demo core-slots-header-words the_slots_header_and_lines_have_their_syntax_faults veral-core/src/schema_parser.rs 'let [class, by, by_field] = words.as_slice() else {' 'let [class, by, by_field, ..] = words.as_slice() else {'
rule_demo core-slots-header-by the_slots_header_and_lines_have_their_syntax_faults veral-core/src/schema_parser.rs 'if by.text != "by" || !is_name(&by_field.text) {' 'if false || !is_name(&by_field.text) {'
rule_demo core-slots-no-continuation the_slots_header_and_lines_have_their_syntax_faults veral-core/src/schema_parser.rs 'LineKind::Continuation => return Err(no_continuation(file, next)), // under a slots table' 'LineKind::Continuation => { cursor.next_line(); } // under a slots table'
rule_demo core-target-shape a_referenced_rule_is_read_by_position_so_its_words_may_name_fields veral-core/src/schema_parser.rs "word.split_once('.')" 'Some((word, word))'
shell_rule_demo core-orphan-scenario a_scenario_that_verifies_nothing_is_a_missing_field_and_an_unknown_requirement_is_an_unknown_term "sedi -e 's/^    verifies+   Requirement\$/    verifies*   Requirement/' veral-core/tests/fixtures/schema.veral"
rule_demo core-d0-gate a_block_the_parser_stopped_inside_is_not_checked_for_what_it_lacks veral-core/src/check.rs 'if block.complete {' 'if block.complete || true {'
rule_demo core-referrers-class only_the_named_class_and_the_named_field_make_a_reference veral-core/src/check.rs '.filter(|block| block.class.text == rule.other_class.text)' '.filter(|block| block.class.text == rule.other_class.text || true)'
rule_demo core-referrers-field only_the_named_class_and_the_named_field_make_a_reference veral-core/src/check.rs '.filter(|line| line.name.text == rule.other_field.text)' '.filter(|line| line.name.text == rule.other_field.text || true)'
rule_demo core-referrers-unfinished a_block_of_the_other_class_that_was_cut_short_still_counts_as_a_reference veral-core/src/check.rs '.filter(|block| block.class.text == rule.other_class.text)' '.filter(|block| block.complete && block.class.text == rule.other_class.text)'
rule_demo core-slot-no-by-line a_slot_table_leaves_a_block_with_no_by_line_or_an_unknown_by_value_to_the_other_checks veral-core/src/check.rs '.find(|line| line.name.text == table.by_field.text)' '.find(|line| line.name.text == table.by_field.text || line.name.text == "p")'
rule_demo core-slot-by-value-no-line a_slot_table_leaves_a_block_with_no_by_line_or_an_unknown_by_value_to_the_other_checks veral-core/src/check.rs '.find(|line| line.value.text == by_line.value.text)' '.find(|line| line.value.text == by_line.value.text || true)'
rule_demo core-show-marks show_needs_the_status_and_the_system_word_to_have_no_mark veral-core/src/show.rs 'class.field(name).filter(|field| field.mark == Mark::One)' 'class.field(name).filter(|field| field.mark == Mark::One || true)'
rule_demo core-show-nothing show_of_data_with_no_requirement_says_so_and_exits_1 veral-core/src/command.rs 'if text.is_empty() {' 'if false && text.is_empty() {'

# the outcome layer: one demo for each refusal check it adds.
rule_demo core-served-no-escape a_goal_that_is_done_needs_a_task_that_serves_it_or_a_reason veral-core/src/check.rs '.is_some_and(|escape| block.fields' '.is_none_or(|escape| !block.fields'
rule_demo core-gate-fail the_gate_names_the_status_line_and_the_serves_line_of_the_outcome_that_is_not_adopted veral-core/src/check.rs 'if actual == v.as_str() {' 'if actual == v.as_str() || true {'
rule_demo core-gate-when-field each_static_check_of_the_gate_has_its_message veral-core/src/schema_validate.rs 'if class.field(&rule.when_field.text).is_none() {' 'if false && class.field(&rule.when_field.text).is_none() {'
rule_demo core-gate-ref-unknown each_static_check_of_the_gate_has_its_message veral-core/src/schema_validate.rs 'faults.push(wording::unknown_field(file, class, &rule.ref_field));' 'let _ = wording::unknown_field(file, class, &rule.ref_field);'
rule_demo core-gate-ref-not-reference each_static_check_of_the_gate_has_its_message veral-core/src/schema_validate.rs 'faults.push(Fault::syntax(file, rule.ref_field.span, sentence, A_CLASS));' 'let _ = Fault::syntax(file, rule.ref_field.span, sentence, A_CLASS);'
rule_demo core-gate-target-unknown each_static_check_of_the_gate_has_its_message veral-core/src/schema_validate.rs 'faults.push(wording::unknown_field(file, target, &rule.target_field));' 'let _ = wording::unknown_field(file, target, &rule.target_field);'
rule_demo core-gate-target-not-enum each_static_check_of_the_gate_has_its_message veral-core/src/schema_validate.rs 'faults.push(Fault::syntax(file, rule.target_field.span, sentence, AN_ENUM));' 'let _ = Fault::syntax(file, rule.target_field.span, sentence, AN_ENUM);'
rule_demo core-gate-target-value each_static_check_of_the_gate_has_its_message veral-core/src/schema_validate.rs 'faults.push(wording::unknown_value(file, target_enum, &rule.target_value));' 'let _ = wording::unknown_value(file, target_enum, &rule.target_value);'
rule_demo core-gate-eighth-word a_gate_is_told_by_its_eighth_word_so_a_field_may_still_be_called_every veral-core/src/schema_parser.rs '.is_some_and(|word| word.text == "has");' '.is_some_and(|word| word.text != "has");'
rule_demo core-placeholder-marker the_marker_is_the_literal_todo_paren_and_only_an_adopted_outcome_is_linted veral-core/src/check.rs 'line.value.text.contains(PLACEHOLDER_MARKER))' 'line.value.text.contains(&PLACEHOLDER_MARKER[..4]))'
rule_demo core-placeholder-found an_adopted_outcome_whose_why_holds_a_placeholder_is_refused veral-core/src/check.rs 'line.value.text.contains(PLACEHOLDER_MARKER))' 'line.value.text.contains(PLACEHOLDER_MARKER) && false)'
rule_demo core-summary-static a_summary_needs_a_class_and_an_enum_field_of_it veral-core/src/schema_validate.rs 'faults.extend(by_enum(file, schema, &summary.class, &summary.by_field, "summary").err());' 'let _ = by_enum(file, schema, &summary.class, &summary.by_field, "summary");'
rule_demo core-summary-zeros the_summary_line_lists_values_in_enum_order_leaves_zeros_out_and_says_none_for_no_instance veral-core/src/report.rs '(number > 0).then(|| format!("{number} {}", value.text))' 'Some(format!("{number} {}", value.text))'
rule_demo core-summary-rank-block the_valid_set_covers_every_standing_and_passes_with_the_outcome_line veral-core/src/report.rs '.filter(|block| !schema.is_rank_block(&block.class.text))' '.filter(|_| true)'
rule_demo core-rank-by-mark each_static_check_of_a_rank_declaration_has_its_message veral-core/src/schema_validate.rs 'if !single {' 'if !single && false {'
rule_demo core-rank-require-subset each_static_check_of_a_rank_declaration_has_its_message veral-core/src/schema_validate.rs 'if known && !rank.allow.iter().any(|each| each.text == value.text) {' 'if false && known && !rank.allow.iter().any(|each| each.text == value.text) {'
rule_demo core-rank-twice-decl each_static_check_of_a_rank_declaration_has_its_message veral-core/src/schema_validate.rs 'earlier.iter().find(|each| each.class.text == rank.class.text)' 'earlier.iter().find(|_| false)'
rule_demo core-rank-value-unknown each_static_check_of_a_rank_declaration_has_its_message veral-core/src/schema_validate.rs 'if !enumeration.values.iter().any(|each| each.text == value.text) {' 'if false && !enumeration.values.iter().any(|each| each.text == value.text) {'
rule_demo core-rank-parse-keyword the_rank_and_summary_lines_have_their_syntax_faults veral-core/src/schema_parser.rs 'if first.text != keyword {' 'if false && first.text != keyword {'
rule_demo core-rank-allow an_outcome_whose_standing_may_not_be_ranked_is_refused_with_what_to_do veral-core/src/check.rs 'if rank.allow.iter().any(|each| each.text == value) {' 'if true || rank.allow.iter().any(|each| each.text == value) {'
rule_demo core-rank-required an_outcome_that_must_be_ranked_and_sits_in_no_tier_is_refused veral-core/src/check.rs 'if first_block && required && !ranked {' 'if first_block && required && !ranked && false {'
rule_demo core-rank-twice an_outcome_in_two_tiers_or_twice_in_one_is_refused veral-core/src/check.rs 'if let Some(earlier) = ranked.get(id) {' 'if let Some(earlier) = ranked.get(id).filter(|_| false) {'
rule_demo core-rank-unknown-id an_id_that_is_no_outcome_in_a_tier_is_refused veral-core/src/check.rs 'if context.instances.first_seen(class, id).is_none() {' 'if false {'
rule_demo core-rank-tier-twice tier_numbers_are_unique_positive_whole_numbers_in_increasing_order veral-core/src/check.rs 'if !written.insert(tier) {' 'if false && !written.insert(tier) {'
rule_demo core-rank-order tier_numbers_are_unique_positive_whole_numbers_in_increasing_order veral-core/src/check.rs '} else if tier < highest {' '} else if false && tier < highest {'
rule_demo core-rank-number tier_numbers_are_unique_positive_whole_numbers_in_increasing_order veral-core/src/check.rs 'text.parse::<u64>().ok().filter(|tier| *tier >= 1)' 'text.parse::<u64>().ok()'
rule_demo core-rank-second-block a_second_rank_block_for_the_class_is_refused_in_any_file veral-core/src/check.rs 'if let Some((first_file, first_line)) = first.get(class) {' 'if let Some((first_file, first_line)) = first.get(class).filter(|_| false) {'
rule_demo core-rank-undeclared a_rank_block_for_a_class_with_no_rank_declaration_is_refused veral-core/src/check.rs 'faults.push(undeclared_rank(schema, data.file, block));' 'let _ = undeclared_rank(schema, data.file, block);'
rule_demo core-show-provisional show_prints_the_derived_priority_best_adopted_tier_else_provisional_else_unranked veral-core/src/show.rs 'Self::Provisional(tier) => write!(f, "tier {tier}, provisional"),' 'Self::Provisional(tier) => write!(f, "tier {tier}"),'
rule_demo core-show-adopted-wins an_adopted_outcome_beats_a_better_ranked_one_that_is_not_adopted veral-core/src/show.rs 'if adopted(&line.value.text) {' 'if adopted(&line.value.text) || true {'

# the outcome layer: one demo for each refusal check that had none, and for the new checks added since.
rule_demo core-gate-condition-value each_static_check_of_the_gate_has_its_message veral-core/src/schema_validate.rs 'faults.extend(bad_value);' 'let _ = bad_value;'
rule_demo core-gate-condition-false the_gate_does_not_ask_when_the_condition_is_false_so_a_draft_serves_what_it_likes veral-core/src/check.rs 'holding_line(block, &rule.when_field.text, &rule.value.text)' 'holding_line(block, &rule.when_field.text, &rule.value.text).or(block.fields.first())'
rule_demo core-gate-target-mark each_static_check_of_the_gate_has_its_message veral-core/src/schema_validate.rs 'if !target_single {' 'if !target_single && false {'
rule_demo core-gate-truncated a_target_that_the_parser_stopped_inside_is_not_gated_for_a_line_it_never_read veral-core/src/check.rs '.value_of(&target.name.text, id, f)' '.value_of(&target.name.text, id, f).or(Some("?"))'
rule_demo core-by-enum-class each_static_check_of_a_rank_declaration_has_its_message veral-core/src/schema_validate.rs '.ok_or_else(|| wording::unknown_class(file, schema, class_word))?;' '.ok_or_else(|| wording::unknown_class(file, schema, class_word)).unwrap_or(&schema.classes[0]);'
rule_demo core-by-enum-field each_static_check_of_a_rank_declaration_has_its_message veral-core/src/schema_validate.rs '.ok_or_else(|| wording::unknown_field(file, class, by_field))?;' '.ok_or_else(|| wording::unknown_field(file, class, by_field)).unwrap_or(&class.fields[0]);'
rule_demo core-by-enum-not-enum a_summary_needs_a_class_and_an_enum_field_of_it veral-core/src/schema_validate.rs 'let Some(TypeKind::Enum(enumeration)) = schema.kind_of(&field.ty.text) else {' 'let Some(TypeKind::Enum(enumeration)) = schema.enums.first().map(TypeKind::Enum) else {'
rule_demo core-rank-by-enum-error each_static_check_of_a_rank_declaration_has_its_message veral-core/src/schema_validate.rs 'faults.push(fault);' 'let _ = fault;'
rule_demo core-summary-twice a_second_summary_of_a_class_is_refused veral-core/src/schema_validate.rs 'faults.extend(repeated_summary(file, &schema.summaries[..index], summary));' 'let _ = repeated_summary(file, &schema.summaries[..index], summary);'
rule_demo core-summary-words the_rank_and_summary_lines_have_their_syntax_faults veral-core/src/schema_parser.rs 'let [class, by, by_field] = &words[..] else {' 'let [class, by, by_field, ..] = &words[..] else {'
rule_demo core-rank-words the_rank_and_summary_lines_have_their_syntax_faults veral-core/src/schema_parser.rs 'let [class, by, by_field] = &words[0..] else {' 'let [class, by, by_field, ..] = &words[0..] else {'
rule_demo core-class-by-field the_rank_and_summary_lines_have_their_syntax_faults veral-core/src/schema_parser.rs 'if !ok {' 'if !ok && false {'
rule_demo core-rank-colon the_rank_and_summary_lines_have_their_syntax_faults veral-core/src/schema_parser.rs "let Some((head, tail)) = rest.split_once(':') else {" "let Some((head, tail)) = rest.split_once(':').or(Some((rest, \"\"))) else {"
rule_demo core-rank-values-empty the_rank_and_summary_lines_have_their_syntax_faults veral-core/src/schema_parser.rs 'if values.is_empty() {' 'if false && values.is_empty() {'
rule_demo core-rank-allow-empty the_rank_and_summary_lines_have_their_syntax_faults veral-core/src/schema_parser.rs 'words.split_first() else {' 'words.split_first().or(Some((&words[0], &words[..]))) else {'
rule_demo core-gate-tail the_tails_of_the_gate_and_of_the_or_part_are_checked_word_by_word veral-core/src/schema_parser.rs 'const GATE_TAIL: [RuleWord; 5] = [' 'const GATE_TAIL: [RuleWord; 5] = [RuleWord::Field, RuleWord::Field, RuleWord::Field, RuleWord::Field, RuleWord::Value]; #[allow(dead_code)] const GATE_TAIL_OLD: [RuleWord; 5] = ['
rule_demo core-escape-tail the_tails_of_the_gate_and_of_the_or_part_are_checked_word_by_word veral-core/src/schema_parser.rs 'const REFERENCED_ESCAPE: [RuleWord; 4] = [' 'const REFERENCED_ESCAPE: [RuleWord; 4] = [RuleWord::Value, RuleWord::Value, RuleWord::Value, RuleWord::Value]; #[allow(dead_code)] const REFERENCED_ESCAPE_OLD: [RuleWord; 4] = ['
rule_demo core-not-placeholder-dispatch the_gate_and_the_other_new_forms_read_into_the_model veral-core/src/schema_parser.rs 'Some(word) if word.text == "placeholder" => (' 'Some(word) if word.text == "placeholder" && false => ('
rule_demo core-rank-digits tier_numbers_are_unique_positive_whole_numbers_in_increasing_order veral-core/src/check.rs '!text.chars().all(|c| c.is_ascii_digit())' 'false'
rule_demo core-rank-first-block an_outcome_that_must_be_ranked_is_asked_once_when_its_id_is_written_twice veral-core/src/check.rs 'if first_block && required && !ranked {' 'if (first_block || true) && required && !ranked {'
rule_demo core-show-require show_reads_the_adopted_value_from_the_require_list_of_the_rank veral-core/src/show.rs '.is_some_and(|standing| rank.require.iter().any(|each| each.text == standing))' '.is_some_and(|standing| standing == "adopted")'
rule_demo core-tier-id-mark an_id_that_is_no_outcome_in_a_tier_is_refused veral-core/src/check.rs 'col: line.value.span.col + offset,' 'col: line.value.span.col + 0 * offset,'

# the refusals of veral emit and veral lint (veral-core/SPEC.md sections 12 and 13). The replacements leave no compiler warning.
rule_demo core-emit-clears-old-file a_fault_exits_1_writes_no_file_and_removes_an_older_one veral-core/src/command.rs 'match std::fs::remove_file(&real_path) {' 'match Ok::<(), std::io::Error>(()) {'
rule_demo core-emit-outside-folder an_input_outside_the_working_folder_is_refused_and_removes_an_older_file veral-core/src/command.rs 'real.strip_prefix(&folder)' 'real.strip_prefix(if false { folder.as_path() } else { Path::new("/") })'
rule_demo core-emit-spec-needed a_schema_with_requirements_needs_a_spec_and_the_spec_is_one_word veral-core/src/command.rs 'if invocation.spec.is_none() && checked.schema.class("Requirement").is_some() {' 'if invocation.spec.is_none() && checked.schema.class("Requirement").is_some() && false {'
rule_demo core-emit-spec-one-word a_schema_with_requirements_needs_a_spec_and_the_spec_is_one_word veral-core/src/command.rs "|| c.is_control() || c == ':')" '|| c.is_control())'
rule_demo core-emit-out-required out_is_required_and_may_not_name_an_input veral-core/src/command.rs 'if verb == Verb::Emit && out.is_none() {' 'if verb == Verb::Emit && out.is_none() && false {'
rule_demo core-emit-out-is-input out_is_required_and_may_not_name_an_input veral-core/src/command.rs '.any(|input| std::fs::canonicalize(folder.join(input)).is_ok_and(|each| each == target))' '.any(|input| std::fs::canonicalize(folder.join(input)).is_ok_and(|each| each == target) && false)'
rule_demo core-emit-out-not-a-spec a_file_that_is_not_a_spec_is_never_removed_not_on_a_fault_and_not_on_success veral-core/src/command.rs 'format.starts_with("veral-spec/")' 'format.starts_with("")'
rule_demo core-emit-refusal-clears-out every_argument_refusal_of_emit_removes_the_older_file veral-core/src/command.rs 'clear_out_named_in(folder, args)?;' 'clear_out_named_in(folder, &[])?;'
rule_demo core-lint-nothing lint_on_faults_behaves_as_check_and_on_nothing_to_lint_is_not_a_pass veral-core/src/command.rs 'if linted.requirements == 0 && linted.outcomes == 0 {' 'if linted.requirements == 0 && linted.outcomes == 0 && false {'
rule_demo core-emit-spec-underscore h2_a_spec_named_underscore_is_refused_because_it_reads_as_no_spec veral-core/src/command.rs 'if spec == "_" {' 'if spec == "_" && false {'
rule_demo core-emit-unhashed h2_a_change_to_an_unhashed_field_moves_no_hash_and_not_the_digest veral-core/src/emit.rs 'pairs.retain(|(name, _)| !class.field(name).is_some_and(|field| field.unhashed));' 'pairs.retain(|(name, _)| !class.field(name).is_some_and(|field| field.unhashed && false));'
rule_demo core-emit-reference-sorted h2_swapping_two_uses_lines_moves_no_hash_and_swapping_two_then_lines_moves_one veral-core/src/emit.rs '(place(name), is_reference(name).then_some(*value))' '(place(name), is_reference(name).then_some(*value).filter(|_| false))'
rule_demo core-emit-rank-sorted h2_the_ids_of_one_tier_have_no_order_and_an_id_in_another_tier_moves_the_hash veral-core/src/emit.rs 'tier.sort_by_key(|(_, id)| *id);' 'tier.sort_by_key(|_| 0);'
rule_demo core-unhashed-twice h2_an_unhashed_field_is_still_checked_and_a_marked_id_or_second_mark_is_refused veral-core/src/schema_parser.rs '"`unhashed` is written once at most."' '"Nothing may follow `unhashed`."'

# veral-verify: the refusals and rules of the binder (binder.veral requirement ids in each test name). Each replacement leaves no
# compiler warning, so a copy that does not compile is not a catch. A demo for a refusal that is an input or output error of the
# machine (a file that cannot be read or written) is not written: no test can make one reliably.
RULE_SCOPE="-p veral-verify -p veral"
rule_demo verify-format-major r145_s49_an_unknown_format_major_is_refused veral-verify/src/spec.rs 'if major != Some(KNOWN_MAJOR) {' 'if major != Some(KNOWN_MAJOR) && false {'
rule_demo verify-hash-scheme r145_s49_an_unknown_hash_scheme_is_refused veral-verify/src/spec.rs 'if scheme != HASH_SCHEME {' 'if scheme != HASH_SCHEME && false {'
rule_demo verify-gate-extra r146_s49_a_missing_or_unknown_format_minor_is_read veral-verify/src/spec.rs 'let format_minor = object.get("format_minor").and_then(Value::as_u64);' 'let format_minor = Some(object.get("format_minor").and_then(Value::as_u64).ok_or_else(|| Refusal::new("no format_minor"))?);'
rule_demo verify-shape-class r148_s50_a_spec_json_without_the_class_scenario_or_requirement_is_refused veral-verify/src/spec.rs 'if !items.iter().any(|item| item.class == class) {' 'if !items.iter().any(|item| item.class == class) && false {'
rule_demo verify-shape-status r148_a_requirement_without_status_and_a_scenario_without_verifies_are_refused veral-verify/src/spec.rs 'item.class == "Requirement" && item.first("status").is_none()' 'item.class == "Requirement" && item.first("status").is_none() && false'
rule_demo verify-run-record-field r148_a_run_record_that_lacks_a_field_it_reads_is_refused veral-verify/src/record.rs 'let tree_fingerprint = json::required_string(&object, "tree_fingerprint", what)?;' 'let tree_fingerprint = json::optional_string(&object, "tree_fingerprint", what)?.unwrap_or_default();'
rule_demo verify-lock-field r148_s50_a_lock_row_that_lacks_a_field_that_the_binder_reads_is_refused veral-verify/src/lock.rs 'harness_hash: json::required_string(&object, "harness_hash", &place)?,' 'harness_hash: json::optional_string(&object, "harness_hash", &place)?.unwrap_or_default(),'
rule_demo verify-lock-duplicate r148_s50_a_lock_row_that_lacks_a_field_that_the_binder_reads_is_refused veral-verify/src/lock.rs 'if rows.iter().any(|each| each.scenario == row.scenario) {' 'if rows.iter().any(|each| each.scenario == row.scenario) && false {'
rule_demo verify-approval-field r132_s44_an_approval_record_that_lacks_one_of_its_fields_is_refused veral-verify/src/links.rs 'by: json::required_string(&object, "by", what)?,' 'by: json::optional_string(&object, "by", what)?.unwrap_or_default(),'
rule_demo verify-event-field r148_r143_an_event_line_that_lacks_a_field_is_refused_and_an_unknown_value_is_kept veral-verify/src/event.rs 'key: json::required_string(&object, "key", what)?,' 'key: json::optional_string(&object, "key", what)?.unwrap_or_default(),'
rule_demo verify-evidence-kind r156_the_evidence_kind_of_a_written_event_is_one_of_the_five veral-verify/src/event.rs 'if !self.evidence_kind.is_known() {' 'if !self.evidence_kind.is_known() && false {'
rule_demo verify-event-order r142_the_event_is_appended_first_and_then_the_lock_row_is_rewritten veral-verify/src/event.rs '    event.append(event_file)?;' '    lock.write_file(lock_file)?; event.append(event_file)?;'
rule_demo verify-event-checks-first r142_a_bad_event_or_an_unreadable_lock_changes_no_file veral-verify/src/event.rs 'let earlier = Lock::read_file(lock_file)?;' 'let earlier = Lock::default();'
rule_demo verify-config-through-emit r138_a_config_with_a_fault_or_without_a_file_is_refused_with_what_veral_says veral-verify/src/config.rs 'if code != 0 {' 'if code > 1 {'
rule_demo verify-config-hash r138_the_config_is_read_through_veral_emit_so_each_root_and_spec_has_an_item_hash veral-verify/src/config.rs 'hash: item.hash.clone(),' 'hash: String::new(),'
rule_demo verify-config-roots r148_a_config_that_holds_no_root_or_no_spec_is_refused veral-verify/src/config.rs 'if specs.is_empty() || roots.is_empty() {' 'if specs.is_empty() || roots.is_empty() && false {'
rule_demo verify-config-field r148_emitted_config_json_that_lacks_a_field_the_binder_reads_is_refused veral-verify/src/config.rs 'if list.is_empty() {' 'if list.is_empty() && false {'
rule_demo verify-results-inside r136_s46_results_inside_the_tree_and_not_ignored_are_refused veral-verify/src/fingerprint.rs 'if is_inside(&parts, &tree) && !is_inside(&parts, &ignore) {' 'if is_inside(&parts, &tree) && !is_inside(&parts, &ignore) && false {'
rule_demo verify-results-outside r135_s46_the_result_paths_and_the_record_folder_are_outside_every_fingerprint veral-verify/src/fingerprint.rs '.chain(root.results.iter().map(|path| (path, "results")))' '.chain(std::iter::empty())'
rule_demo verify-record-outside r135_s46_the_result_paths_and_the_record_folder_are_outside_every_fingerprint veral-verify/src/fingerprint.rs $'|each| shown(each)),\n        parts,' $'|each| shown(each)),\n        parts.filter(|_| false),'
rule_demo verify-ignore-list r137_the_effective_ignore_list_is_the_declared_ignores_then_the_results_and_the_record_folder veral-verify/src/fingerprint.rs 'list.join(", ")' 'list.join(" ")'
rule_demo verify-path-escape a_tree_path_that_leaves_the_config_folder_or_is_missing_is_refused veral-verify/src/fingerprint.rs 'Component::Normal(name) => match name.to_str() {' 'Component::ParentDir => {} Component::Normal(name) => match name.to_str() {'
rule_demo verify-exit-code r132_s44_a_run_record_an_event_file_and_an_approval_record_that_lack_a_field_are_exit_2 veral-verify/src/cli.rs '            EXIT_REFUSED' '            EXIT_REFUSED - 1'
rule_demo verify-tolerate-unknown r120_s39_an_unknown_value_in_a_closed_list_is_kept_and_never_refused veral-verify/src/closed.rs 'other => Self::Unknown(other.to_string()),' 'other => panic!("unknown {other}"),'
rule_demo verify-natural-order r90_a_lock_has_one_sorted_line_for_each_scenario veral-verify/src/lock.rs 'one.len().cmp(&other.len()).then_with(|| one.cmp(other))' 'one.cmp(other)'
rule_demo verify-test-ids-sorted r90_a_lock_row_holds_only_what_verify_compares veral-verify/src/lock.rs 'test_ids.sort();' 'test_ids.sort_by(|a, b| b.cmp(a));'
rule_demo verify-lock-extra-key r90_a_lock_row_holds_only_what_verify_compares veral-verify/src/lock.rs '"accepted_by": self.accepted_by,' '"accepted_by": self.accepted_by, "red_commit": "x",'
rule_demo verify-event-claim r143_the_event_has_the_ledgers_fields_and_no_chain_field veral-verify/src/event.rs '"evidence_kind": self.evidence_kind.as_str(),' '"evidence_kind_x": self.evidence_kind.as_str(),'
rule_demo verify-event-subject r143_the_event_has_the_ledgers_fields_and_no_chain_field veral-verify/src/event.rs 'object.insert("subject".into(), json!(self.subject));' 'object.insert("subject_x".into(), json!(self.subject));'
rule_demo verify-event-property r143_the_event_has_the_ledgers_fields_and_no_chain_field veral-verify/src/event.rs '"property": self.property,' '"property_x": self.property,'
rule_demo verify-event-claim-empty r143_an_event_that_cannot_be_written_whole_is_refused veral-verify/src/event.rs 'if self.property.is_empty() || self.verdict.is_empty() || self.error_side.is_empty() {' 'if (self.property.is_empty() || self.verdict.is_empty() || self.error_side.is_empty()) && false {'
rule_demo verify-event-key-empty r143_an_event_that_cannot_be_written_whole_is_refused veral-verify/src/event.rs 'if self.key.is_empty() || self.subject.is_empty() {' 'if (self.key.is_empty() || self.subject.is_empty()) && false {'
rule_demo verify-event-red-kind r143_an_event_that_cannot_be_written_whole_is_refused veral-verify/src/event.rs 'if !red_kind.is_known() {' 'if !red_kind.is_known() && false {'
rule_demo verify-event-kind r156_the_evidence_kind_of_a_written_event_is_one_of_the_five veral-verify/src/event.rs 'if !self.kind.is_known() {' 'if !self.kind.is_known() && false {'
rule_demo verify-accept-guard r142_an_accept_that_finds_another_one_running_is_refused_and_writes_nothing veral-verify/src/event.rs '.create_new(true)' '.create(true)'
rule_demo verify-event-newline r142_an_event_file_that_a_crash_left_without_a_final_newline_still_reads_after_the_next_append veral-verify/src/event.rs "if last[0] != b'\\n' {" "if last[0] != b'\\n' && false {"
rule_demo verify-lock-row-red-kind r142_a_lock_row_with_a_red_kind_that_is_not_known_is_refused_before_the_first_write veral-verify/src/event.rs 'if !row.red_kind.is_known() {' 'if !row.red_kind.is_known() && false {'
rule_demo verify-symlink-outside r135_a_link_whose_target_leaves_the_folder_is_refused veral-verify/src/fingerprint.rs 'if !link_stays_inside(base, path, &target) {' 'if !link_stays_inside(base, path, &target) && false {'
rule_demo verify-symlink-prefix r135_a_tree_path_through_a_link_that_leaves_the_folder_is_refused veral-verify/src/fingerprint.rs '&& parent.canonicalize().is_ok_and(|real| !real.starts_with(base))' '&& parent.canonicalize().is_ok_and(|real| !real.starts_with(base) && false)'
rule_demo verify-config-results-read r136_s46_a_config_with_results_inside_the_tree_and_not_ignored_is_refused_when_it_is_read veral-verify/src/config.rs 'check_results(root)?;' 'let _ = check_results(root);'
rule_demo verify-ignore-covers r137_an_ignore_that_covers_a_whole_tree_path_is_refused veral-verify/src/fingerprint.rs 'find(|(each, _)| covered.starts_with(each))' 'find(|(each, _)| covered.starts_with(each) && false)'
rule_demo verify-folder-absolute r135_a_record_folder_that_is_not_an_absolute_path_is_refused veral-verify/src/fingerprint.rs 'if !record_folder.is_absolute() {' 'if !record_folder.is_absolute() && false {'
rule_demo verify-dot-ignore r137_a_path_that_is_the_whole_folder_is_printed_as_a_dot veral-verify/src/fingerprint.rs '".".to_string()' 'String::new()'
rule_demo verify-resolve-folder r135_a_folder_given_through_a_link_to_the_config_folder_is_inside_even_when_it_is_not_made_yet veral-verify/src/fingerprint.rs 'missing.push(head.file_name()?);' 'missing.push(head.file_name()?); if missing.len() > 0 { return None; }'
rule_demo verify-config-file-name r138_a_refusal_from_veral_names_the_file_that_was_read veral-verify/src/config.rs '.replace("config.veral", &shown.display().to_string())' '.replace(&shown.display().to_string(), "config.veral")'
rule_demo verify-config-spec-files r148_emitted_config_json_that_lacks_a_field_the_binder_reads_is_refused veral-verify/src/config.rs 'if files.is_empty() {' 'if files.is_empty() && false {'
rule_demo verify-usage r148_a_file_that_is_missing_or_a_use_that_cannot_run_is_exit_2 veral-verify/src/cli.rs '_ => Err(Refusal::new(USAGE)),' '_ => Ok((0, String::new())),'
rule_demo verify-unknown-kind r148_a_file_that_is_missing_or_a_use_that_cannot_run_is_exit_2 veral-verify/src/cli.rs 'other => Err(Refusal::new(format!("unknown kind `{other}`\n{USAGE}"))),' 'other => Ok(other.to_string()),'
rule_demo verify-no-root r148_stubs_for_a_root_that_is_not_there_or_with_a_missing_argument_is_exit_2 veral-verify/src/cli.rs '.ok_or_else(|| Refusal::new(format!("config: it has no Root `{root}`")))?;' '.unwrap_or(&loaded.roots[0]);'
rule_demo verify-event-append r142_the_event_is_appended_first_and_then_the_lock_row_is_rewritten veral-verify/src/event.rs '.append(true)' '.write(true).truncate(true)'
rule_demo verify-implements-field r130_s43_implements_is_its_own_record_of_a_requirement_a_root_and_a_function veral-verify/src/links.rs 'function: json::required_string(&object, "function", what)?,' 'function: json::optional_string(&object, "function", what)?.unwrap_or_default(),'

# stubs, run, the Rust adapter, red kinds. Same rules as above: each replacement leaves no compiler warning; test names carry the
# requirement ids.
rule_demo verifyc-job-name r48_the_record_name_is_the_root_and_the_run_id_and_names_that_are_not_plain_are_refused veral-verify/src/run.rs ' && text != ".." {' ' {'
rule_demo verifyc-job-length r48_the_record_name_is_the_root_and_the_run_id_and_names_that_are_not_plain_are_refused veral-verify/src/run.rs '(1..=128).contains(&text.len())' '(1..=129).contains(&text.len())'
rule_demo verifyc-job-chars r48_the_record_name_is_the_root_and_the_run_id_and_names_that_are_not_plain_are_refused veral-verify/src/run.rs "matches!(each, '.' | '_' | '-')" "matches!(each, '.' | '_' | '-' | '/')"
rule_demo verifyc-empty-command r148_a_run_with_no_command_or_no_separator_is_exit_2 veral-verify/src/run.rs 'return Err(Refusal::new("run: the test command is empty"));' 'return Err(Refusal::new("run: x"));'
rule_demo verifyc-spec-of-root r148_a_spec_json_of_another_spec_is_refused_before_the_command_starts veral-verify/src/run.rs 'if compiled.spec.as_deref() != Some(root.spec.as_str()) {' 'if compiled.spec.as_deref() != Some(root.spec.as_str()) && false {'
rule_demo verifyc-record-exists r48_a_record_is_never_overwritten_and_a_second_run_of_one_id_is_refused_before_its_command_starts veral-verify/src/run.rs 'if std::fs::symlink_metadata(&record_file).is_ok() {' 'if std::fs::symlink_metadata(&record_file).is_ok() && false {'
rule_demo verifyc-delete-results r38_the_declared_result_paths_are_deleted_before_the_command_starts veral-verify/src/run.rs 'delete_results(&base, root, request.record_folder, request.config)?;' 'let _ = delete_results;'
rule_demo verifyc-delete-covers r38_a_result_path_that_covers_a_tree_path_is_refused_and_nothing_is_deleted_or_started veral-verify/src/run.rs 'if parts.is_empty() || tree.iter().any(|each| each.starts_with(&parts)) {' 'if parts.is_empty() || tree.iter().any(|each| each.starts_with(&parts)) && false {'
rule_demo verifyc-delete-link r38_a_result_path_that_is_a_link_is_removed_and_never_followed veral-verify/src/run.rs 'Ok(_) => std::fs::remove_file(&path),' 'Ok(_) => std::fs::write(&path, b""),'
rule_demo verifyc-moved r42_a_tree_that_moved_during_the_run_is_invalid veral-verify/src/run.rs 'if after.value != before.value {' 'if after.value != before.value && false {'
rule_demo verifyc-nextest-profile the_nextest_profile_of_the_document_is_in_the_repository_config .config/nextest.toml 'retries = 0' 'retries = 2'
rule_demo verifyc-result-missing r43_a_declared_result_file_that_is_missing_after_the_run_is_invalid veral-verify/src/run.rs 'for file in result_files(&path, result)? {' 'for file in result_files(&path, result).unwrap_or_default() {'
rule_demo verifyc-result-regular r43_a_result_that_is_a_link_or_malformed_is_invalid_and_a_folder_of_results_is_read_whole veral-verify/src/run.rs 'if meta.is_file() {' 'if !meta.is_dir() {'
rule_demo verifyc-result-folder-empty r43_a_result_folder_with_no_xml_file_is_a_missing_result veral-verify/src/run.rs 'if files.is_empty() {' 'if files.is_empty() && false {'
rule_demo verifyc-no-claimed r44_a_run_with_no_claimed_test_is_invalid veral-verify/src/run.rs 'if claimed == 0 {' 'if claimed == 0 && false {'
rule_demo verifyc-silent-fail r93_a_command_that_fails_while_no_test_fails_is_invalid veral-verify/src/run.rs 'if exit_code != 0 && !tests.iter().any(|test| failed(&test)) {' 'if exit_code != 0 && !tests.iter().any(|test| failed(&test)) && false {'
rule_demo verifyc-unclaimed-list r45_an_unclaimed_failure_alone_does_not_make_the_run_invalid_and_is_listed veral-verify/src/run.rs '.filter(|test| failed(test) && !is_claimed(&test.test_id))' '.filter(|test| failed(test) && is_claimed(&test.test_id))'
rule_demo verifyc-fsw-new r48_r71_a_file_or_a_link_at_the_name_is_never_replaced_and_leaves_no_temporary_file veral-verify/src/fsw.rs 'std::fs::hard_link(&temporary, path)' 'std::fs::rename(&temporary, path)'
# a temporary name that is taken: what is there is neither removed nor written through (the lock is written by the same code)
rule_demo verifyc-fsw-temporary r48_a_file_already_at_the_temporary_name_is_neither_written_nor_removed veral-verify/src/fsw.rs '.map_err(refusal)?;' '.map_err(|error| { let _ = std::fs::remove_file(&temporary); refusal(error) })?;'
rule_demo verify-lock-temporary r142_a_link_already_at_the_temporary_name_of_a_lock_is_never_followed veral-verify/src/fsw.rs '.create_new(true)' '.create(true).truncate(true)'
# an event with no run id for each record is refused when it is read and when it is written (R-209)
rule_demo verify-event-run-ids-read r209_an_event_line_with_no_run_ids_or_not_one_for_each_record_is_refused veral-verify/src/event.rs 'check_run_ids(&record_digests, &run_ids, what)?;' 'let _ = check_run_ids(&record_digests, &run_ids, what);'
rule_demo verify-event-run-ids-write r209_an_event_with_no_run_ids_or_not_one_for_each_record_is_never_written veral-verify/src/event.rs 'check_run_ids(&self.record_digests, &self.run_ids, what)?;' 'let _ = check_run_ids(&self.record_digests, &self.run_ids, what);'
rule_demo verifyc-stubs-keep r71_an_existing_scenario_file_is_never_overwritten_and_is_reported_as_kept veral-verify/src/stubs.rs 'if is_there(&path) {' 'if is_there(&path) && false {'
rule_demo verifyc-stubs-folder r135_a_scenario_folder_that_is_a_link_to_outside_is_refused_and_nothing_is_written veral-verify/src/stubs.rs 'place(base, &root.scenarios, "scenarios", true)' 'place(base, &root.scenarios, "scenarios", false)'
rule_demo verifyc-stubs-spec r148_stubs_for_the_compiled_form_of_another_spec_are_refused veral-verify/src/stubs.rs 'Some(found) if found == root.spec => Ok(()),' 'Some(found) if found == root.spec || true => Ok(()),'
rule_demo verifyc-assert-empty r64_only_an_assertion_in_the_test_s_own_scenario_file_is_a_failure_of_kind_assert veral-verify/src/rust_adapter.rs 'return !expression.trim().is_empty();' 'return expression.len() < 1000;'
rule_demo verifyc-assert-sides r64_only_an_assertion_in_the_test_s_own_scenario_file_is_a_failure_of_kind_assert veral-verify/src/rust_adapter.rs '&& message.get(1).is_some_and(|line| line.starts_with("  left: "))' '&& (message.get(1).is_some_and(|line| line.starts_with("  left: ")) || true)'
rule_demo verifyc-assert-right r64_only_an_assertion_in_the_test_s_own_scenario_file_is_a_failure_of_kind_assert veral-verify/src/rust_adapter.rs '&& message.get(2).is_some_and(|line| line.starts_with(" right: "))' '&& (message.get(2).is_some_and(|line| line.starts_with(" right: ")) || true)'
rule_demo verifyc-assert-custom r64_only_an_assertion_in_the_test_s_own_scenario_file_is_a_failure_of_kind_assert veral-verify/src/rust_adapter.rs '.is_some_and(|tail| tail.is_empty() || tail.starts_with(": "))' '.is_some_and(|tail| tail.is_empty())'
rule_demo verifyc-assert-file r64_only_an_assertion_in_the_test_s_own_scenario_file_is_a_failure_of_kind_assert veral-verify/src/rust_adapter.rs 'in_folder && file == format!("{token}.rs")' 'in_folder && (file == format!("{token}.rs") || file.ends_with(".rs"))'
rule_demo verifyc-assert-folder r64_only_an_assertion_in_the_test_s_own_scenario_file_is_a_failure_of_kind_assert veral-verify/src/rust_adapter.rs 'in_folder && file == format!("{token}.rs")' '(in_folder || true) && file == format!("{token}.rs")'
rule_demo verifyc-assert-first r64_the_first_panic_of_the_failure_text_decides_in_both_orders veral-verify/src/rust_adapter.rs 'return if asserted {' 'if !asserted { continue; } return if asserted {'
rule_demo verifyc-assert-failure-only r64_a_panic_that_only_the_system_err_holds_does_not_make_a_failure_an_assertion veral-verify/src/rust_adapter.rs 'failure_kind(&failure.text, scenarios, name)' 'failure_kind(&case.first_named(&["system-err"]).map_or(failure.text.clone(), |each| each.text.clone()), scenarios, name)'
rule_demo verifyc-assert-header r64_a_line_that_only_holds_the_words_panicked_at_is_not_a_panic_header veral-verify/src/rust_adapter.rs "if line.starts_with(\"thread '\")" 'if line.starts_with("")'
rule_demo verifyc-record-sort r39_the_tests_of_a_record_are_sorted_by_test_id_in_byte_order_whatever_the_order_of_the_result_file veral-verify/src/run.rs 'tests.sort_by(|a, b| a.test_id.as_bytes().cmp(b.test_id.as_bytes()));' 'let _ = &tests;'
rule_demo verifyc-record-sort-bytes r39_the_tests_of_a_record_are_sorted_by_test_id_in_byte_order_whatever_the_order_of_the_result_file veral-verify/src/run.rs 'tests.sort_by(|a, b| a.test_id.as_bytes().cmp(b.test_id.as_bytes()));' 'tests.sort_by(|a, b| a.test_id.len().cmp(&b.test_id.len()));'
rule_demo verifyc-retry r20_a_result_with_a_retry_is_refused_because_a_test_is_never_rerun veral-verify/src/rust_adapter.rs 'if let Some(retry) = case.first_of(&RETRIES) {' 'if let Some(retry) = case.first_of(&RETRIES).filter(|_| false) {'
rule_demo verifyc-skip-reason r16_r17_a_skipped_test_is_a_skip_with_a_reason_from_the_fixed_list_and_never_a_pass veral-verify/src/rust_adapter.rs 'result.skip_reason = Some(SkipReason::Ignored);' 'result.skip_reason = Some(SkipReason::RunnerSkip);'
rule_demo verifyc-adapter-lookup r72_a_language_with_no_adapter_is_a_fault_of_the_config veral-verify/src/adapter.rs '"rust" => Ok(&RUST),' '"rust" | "kotlin" => Ok(&RUST),'
rule_demo verifyc-stub-text r87_the_stub_text_of_a_config_is_lines_or_ids_and_nothing_else veral-verify/src/adapter.rs '"ids" => Ok(Self::Ids),' '"ids" | "Ids" => Ok(Self::Ids),'
rule_demo verifyc-stub-no-then r70_a_scenario_with_no_then_line_or_a_line_that_would_break_a_comment_gets_no_stub veral-verify/src/rust_adapter.rs 'if scenario.then.is_empty() {' 'if scenario.then.is_empty() && false {'
rule_demo verifyc-stub-linebreak r70_a_scenario_with_no_then_line_or_a_line_that_would_break_a_comment_gets_no_stub veral-verify/src/rust_adapter.rs "if text.chars().any(|each| each.is_control() && each != '\\t') {" "if text.chars().any(|each| each.is_control() && each != '\\t') && false {"
rule_demo verifyc-stub-ids-copy r87_a_stub_of_ids_copies_no_scenario_line_and_a_stub_of_lines_copies_them veral-verify/src/rust_adapter.rs 'if text == StubText::Lines {' 'if text == StubText::Lines || true {'
rule_demo verifyc-token r149_the_scenario_token_is_the_lowercase_id_with_underscores_and_nothing_else_is_taken veral-verify/src/rust_adapter.rs 'if !starts_well || !all_plain {' 'if (!starts_well && false) || !all_plain {'
rule_demo verifyc-marker r82_the_stub_marker_line_is_in_each_stub_and_is_found_only_as_a_whole_line veral-verify/src/rust_adapter.rs 'line.trim_end() == MARKER' 'line.contains(MARKER)'
rule_demo verifyc-then-number r149_stubs_ids_name_each_test_then_n_for_the_number_of_its_then_line veral-verify/src/rust_adapter.rs 'for number in 1..=scenario.then.len() {' 'for number in 0..scenario.then.len() {'
rule_demo verifyc-single-two r79_no_name_two_names_an_unknown_name_and_mutant_are_each_refused veral-verify/src/redkind.rs 'let [name] = names else {' 'let [name, ..] = names else {'
rule_demo verifyc-single-mutant r79_no_name_two_names_an_unknown_name_and_mutant_are_each_refused veral-verify/src/redkind.rs 'RedKind::Mutant => Err(Refusal::new("the red kind `mutant` is not built before slice 5")),' 'RedKind::Mutant => Ok(RedKind::Mutant),'
rule_demo verifyc-single-unknown r79_no_name_two_names_an_unknown_name_and_mutant_are_each_refused veral-verify/src/redkind.rs 'RedKind::Unknown(unknown) => Err(Refusal::new(format!("the red kind `{unknown}` is not known"))),' 'RedKind::Unknown(unknown) => Ok(RedKind::Unknown(unknown)),'
rule_demo verifyc-is-red r64_only_a_failed_test_of_kind_assert_is_red veral-verify/src/redkind.rs 'test.failure_kind == Some(FailureKind::Assert)' 'test.failure_kind != Some(FailureKind::Other)'
rule_demo verifyc-red-order r36_the_red_kinds_are_counted_under_the_name_red_in_a_fixed_order veral-verify/src/redkind.rs '[RedKind::Tdd, RedKind::Demo, RedKind::None]' '[RedKind::None, RedKind::Demo, RedKind::Tdd]'
rule_demo verifyc-xml-close r148_a_result_file_that_is_not_well_formed_is_refused veral-verify/src/junit.rs '|| open.last().is_none_or(|element| element.name != name)' '|| open.last().is_none_or(|element| element.name != name && false)'
rule_demo verifyc-xml-depth a_result_file_may_nest_64_levels_and_not_65 veral-verify/src/junit.rs 'pub const MAX_DEPTH: usize = 64;' 'pub const MAX_DEPTH: usize = 6400;'
rule_demo verifyc-xml-root r148_a_result_file_that_is_not_well_formed_is_refused veral-verify/src/junit.rs 'if document.children.is_empty() {' 'if document.children.is_empty() && false {'
rule_demo verifyc-xml-outside-text r148_a_result_file_that_is_not_well_formed_is_refused veral-verify/src/junit.rs 'if !document.text.trim().is_empty() {' 'if !document.text.trim().is_empty() && false {'
rule_demo verifyc-xml-attr r148_a_result_file_that_is_not_well_formed_is_refused veral-verify/src/junit.rs 'if key.is_empty() || key.contains(char::is_whitespace) {' 'if key.is_empty() {'
rule_demo verifyc-xml-utf8 r148_a_result_file_that_is_not_well_formed_is_refused veral-verify/src/rust_adapter.rs '.map_err(|_| Refusal::new("result file: it is not valid UTF-8 text"))?;' '.or_else(|_| Ok::<&str, Refusal>("<a/>"))?;'
rule_demo verifyc-xml-name r148_a_result_file_that_is_not_well_formed_is_refused veral-verify/src/rust_adapter.rs '.filter(|value| !value.is_empty())' '.or(Some("x"))'
rule_demo verifyc-stubs-dup r70_a_scenario_that_cannot_be_stubbed_stops_everything_before_the_first_write veral-verify/src/stubs.rs 'if let Some(other) = tokens.insert(token.clone(), scenario.id.clone()) {' 'if let Some(other) = tokens.insert(token.clone(), scenario.id.clone()).filter(|_| false) {'
rule_demo verifyc-harness-dup r88_a_run_after_a_stop_between_the_harness_and_the_stub_writes_the_stub_and_no_second_line veral-verify/src/stubs.rs 'if text.lines().any(|each| each.trim() == line) {' 'if false && text.lines().any(|each| each.trim() == line) {'
rule_demo verifyc-harness-newline r88_a_harness_that_is_new_or_has_no_final_newline_is_written_whole veral-verify/src/stubs.rs "if !text.is_empty() && !text.ends_with('\\n') {" "if !text.is_empty() && !text.ends_with('\\n') && false {"
rule_demo verifyc-harness-link r88_a_harness_file_that_is_a_link_is_refused_and_no_stub_is_written veral-verify/src/stubs.rs 'if !std::fs::symlink_metadata(&path).is_ok_and(|meta| meta.is_file()) {' 'if !std::fs::symlink_metadata(&path).is_ok_and(|meta| meta.is_file()) && false {'
rule_demo verifyc-claim-header r1_a_scenario_file_claims_only_through_its_name_and_a_header_that_agree_with_the_spec veral-verify/src/stubs.rs 'first_line(&path).as_deref() == Some(adapter.header_line(&root.spec, &scenario.id).as_str())' 'first_line(&path).is_some()'

# the re-run of red in a temporary folder, accept, the accept guard, the event file and verify.
# (The crate denies warnings, so each breakage leaves no unused name and no unreachable arm; a copy that does not compile is not a catch.)
rule_demo verifyd-by-spaces r126_a_by_of_only_spaces_is_refused_and_writes_nothing veral-verify/src/accept.rs 'if by.trim().is_empty() {' 'if by.is_empty() {'
rule_demo verifyd-no-git r148_a_tdd_accept_with_no_git_on_the_path_is_refused veral-verify/src/gate.rs '.find(|file| is_program(file))' '.find(|file| is_program(file)).or_else(|| Some(PathBuf::from("/usr/bin/git")))'
# (the only folder that this breakage removes is the one the test planted, inside the test's own temporary folder)
rule_demo verifyd-planted-kept r153_a_folder_that_the_accept_did_not_make_is_never_removed_even_at_the_name_it_would_use veral-verify/src/gate.rs 'std::fs::create_dir(&wanted).map_err(fail)?;' 'std::fs::create_dir(&wanted).map_err(|error| { let _ = std::fs::remove_dir_all(&wanted); fail(error) })?;'
# (only the one test is run, with a temporary folder of its own: the other red runs would leave their folders in the system's)
RULE_SCOPE="-p veral-verify -p veral -E test(r124_r153_a_tdd_accept_makes_its_own_temporary_worktree_and_leaves_none)"
rule_demo verifyd-own-removed r124_r153_a_tdd_accept_makes_its_own_temporary_worktree_and_leaves_none veral-verify/src/gate.rs 'std::fs::remove_dir_all(&self.folder).map_err' 'Ok::<(), std::io::Error>(()).map_err'
RULE_SCOPE="-p veral-verify -p veral"
rule_demo verifyd-red-kind r64_a_failure_of_kind_other_is_not_red_and_the_refusal_names_the_fix veral-verify/src/gate.rs 'if test.failure_kind != Some(FailureKind::Assert) {' 'if false && test.failure_kind != Some(FailureKind::Assert) {'
rule_demo verifyd-red-extra r125_the_red_run_holds_the_same_claimed_ids_each_failed_with_kind_assert veral-verify/src/gate.rs '.find(|id| !wanted.contains_key(*id))' '.find(|id| false && !wanted.contains_key(*id))'
rule_demo verifyd-red-missing r125_the_red_run_holds_the_same_claimed_ids_each_failed_with_kind_assert veral-verify/src/gate.rs 'let Some(test) = found.get(id) else {' 'let Some(test) = found.get(id).or_else(|| found.values().next()) else {'
rule_demo verifyd-accept-stub r82_a_scenario_file_that_is_still_a_stub_is_not_accepted veral-verify/src/accept.rs 'if claim.stub {' 'if false && claim.stub {'
rule_demo verifyd-accept-tree r126_the_green_record_is_of_this_tree_and_every_test_of_the_scenario_passed veral-verify/src/accept.rs 'if record.tree_fingerprint != now {' 'if false && record.tree_fingerprint != now {'
rule_demo verifyd-accept-judge r126_the_green_record_is_of_this_tree_and_every_test_of_the_scenario_passed veral-verify/src/accept.rs 'judge(&record.tests, record.exit_code, &is_claimed).map_err(invalid_run)?;' 'let _ = judge(&record.tests, record.exit_code, &is_claimed).map_err(invalid_run);'
rule_demo verifyd-accept-passed r126_the_green_record_is_of_this_tree_and_every_test_of_the_scenario_passed veral-verify/src/accept.rs 'if test.result != TestResult::Pass {' 'if false && test.result != TestResult::Pass {'
rule_demo verifyd-accept-none-passed r126_a_green_record_that_holds_no_test_of_the_scenario_is_refused_whatever_the_stubs_setting veral-verify/src/accept.rs 'if ids.is_empty() {' 'if false && ids.is_empty() {'
rule_demo verifyd-approval r60_a_changed_requirement_is_accepted_only_with_an_approval_reference veral-verify/src/accept.rs 'request.approval.is_none()' 'false'
rule_demo verifyd-names-extra r150_under_stubs_ids_a_test_with_no_then_line_and_a_then_line_with_no_test_are_each_refused_alone veral-verify/src/accept.rs '.find(|name| !wanted.iter().any(|each| each == *name))' '.find(|name| false && !wanted.iter().any(|each| each == *name))'
rule_demo verifyd-names-missing r150_under_stubs_ids_a_test_with_no_then_line_and_a_then_line_with_no_test_are_each_refused_alone veral-verify/src/accept.rs '.find(|name| !found.iter().any(|each| each == name))' '.find(|name| false && !found.iter().any(|each| each == name))'
rule_demo verifyd-names-lines r150_under_stubs_ids_the_tests_are_named_then_n_for_a_then_line_of_the_scenario veral-verify/src/accept.rs 'if setup.spec.stubs != "ids" {' 'if false && setup.spec.stubs != "ids" {'
rule_demo verifyd-red-tdd-record r79_a_scenario_has_one_red_kind_that_the_binder_knows_and_that_fits_its_evidence veral-verify/src/accept.rs '(RedKind::Tdd, None, _) => {' '(RedKind::Tdd, None, _) if false => {'
rule_demo verifyd-red-record-other r79_a_scenario_has_one_red_kind_that_the_binder_knows_and_that_fits_its_evidence veral-verify/src/accept.rs '(_, None, None) => {}' '(RedKind::Demo | RedKind::None, _, _) => {}'
rule_demo verifyd-red-check r63_r64_r125_tdd_needs_a_red_run_in_which_each_test_failed_by_assertion veral-verify/src/accept.rs 'check_red(&red, &green.record, &claim.token, setup.adapter)?;' 'let _ = check_red(&red, &green.record, &claim.token, setup.adapter);'
rule_demo verifyd-red-tree r124_a_red_record_of_another_tree_than_the_red_commit_is_refused_and_no_worktree_is_left veral-verify/src/gate.rs 'if at_commit != red_fingerprint {' 'if false && at_commit != red_fingerprint {'
rule_demo verifyd-harness-file r97_a_harness_accept_refuses_the_whole_root_when_one_scenario_file_changed veral-verify/src/accept.rs 'if claim.file_hash != old.test_file_hash {' 'if false && claim.file_hash != old.test_file_hash {'
rule_demo verifyd-harness-pin r97_a_harness_accept_refuses_the_whole_root_when_the_pin_of_one_scenario_changed_in_the_spec veral-verify/src/accept.rs 'item.pin() != old.scenario_pin' 'false && item.pin() != old.scenario_pin'
rule_demo verifyd-harness-tests r97_r141_a_harness_accept_refuses_a_green_record_whose_tests_are_not_the_tests_of_the_row veral-verify/src/accept.rs 'if passed_ids(&setup, &green, &claim.token, id)? != old.test_ids {' 'if { passed_ids(&setup, &green, &claim.token, id)?; false } {'
rule_demo verifyd-event-latest r126_r128_the_latest_event_of_a_scenario_backs_its_row_and_an_older_one_does_not veral-verify/src/evidence.rs '.rev()' ''
rule_demo verifyd-guard-live a_guard_of_a_live_process_an_unreadable_guard_and_a_clearing_in_progress_are_all_refused veral-verify/src/event.rs 'if process_is_there(pid) {' 'if false && process_is_there(pid) {'
rule_demo verifyd-proc-own a_folder_that_does_not_list_our_own_process_counts_the_process_as_there veral-verify/src/event.rs 'lookup(std::process::id()).is_ok() && ' 'true && '
rule_demo verifyd-proc-init a_folder_that_does_not_list_process_1_counts_the_process_as_there veral-verify/src/event.rs '&& lookup(1).is_ok()' '&& true'
rule_demo verifyd-proc-error a_lookup_that_fails_with_an_error_other_than_not_found_counts_the_process_as_there veral-verify/src/event.rs 'Err(error) if error.kind() == std::io::ErrorKind::NotFound' 'Err(_)'
shell_rule_demo verifyd-guard-unreadable a_guard_of_a_live_process_an_unreadable_guard_and_a_clearing_in_progress_are_all_refused "sedi -e 's/let Some(pid) = guard_pid(&held) else {/let Some(pid) = guard_pid(\&held).or(Some(4_000_000)) else {/' -e 's/if guard_pid(&now) != Some(dead_pid) {/if guard_pid(\&now) != Some(dead_pid) \&\& false {/' veral-verify/src/event.rs"
rule_demo verifyd-guard-clearing a_guard_of_a_live_process_an_unreadable_guard_and_a_clearing_in_progress_are_all_refused veral-verify/src/event.rs $'.map_err(|_| {\n                busy(&format!(\n                    " (another accept is clearing it; if none is, remove {})",\n                    clearing.display()\n                ))\n            })?;' '.ok();'
rule_demo verifyd-guard-note a_guard_of_a_process_that_is_gone_is_cleared_with_a_note_and_the_accept_goes_on veral-verify/src/event.rs 'Ok((Self { path }, Some(note)))' 'Ok((Self { path }, Some(note).filter(|_| false)))'
rule_demo verifyd-cut-line-read an_event_line_cut_in_the_middle_is_refused_with_the_fix_and_the_file_is_not_changed veral-verify/src/event.rs 'Err(refusal) if cut_last && number + 1 == lines.len() =>' 'Err(refusal) if false && cut_last && number + 1 == lines.len() =>'
rule_demo verifyd-cut-line-append an_event_line_cut_in_the_middle_is_refused_with_the_fix_and_the_file_is_not_changed veral-verify/src/event.rs 'if let Err(refusal) = Self::read_line(tail) {' 'if let (false, Err(refusal)) = (true, Self::read_line(tail)) {'
rule_demo verifyd-backs-pin r126_a_hand_edit_of_any_field_that_the_event_backs_makes_the_row_unaccepted veral-verify/src/evidence.rs '.starts_with(&row.scenario_pin)' '.starts_with("")'
rule_demo verifyd-backs-file r126_a_hand_edit_of_any_field_that_the_event_backs_makes_the_row_unaccepted veral-verify/src/evidence.rs '&& same("test_file", &row.test_file_hash)' '&& (true || same("test_file", &row.test_file_hash))'
rule_demo verifyd-backs-harness r126_a_hand_edit_of_any_field_that_the_event_backs_makes_the_row_unaccepted veral-verify/src/evidence.rs '&& same("harness", &row.harness_hash)' '&& (true || same("harness", &row.harness_hash))'
rule_demo verifyd-backs-root r126_a_hand_edit_of_any_field_that_the_event_backs_makes_the_row_unaccepted veral-verify/src/evidence.rs '&& same("root", &row.root_hash)' '&& (true || same("root", &row.root_hash))'
rule_demo verifyd-backs-spec r126_a_hand_edit_of_any_field_that_the_event_backs_makes_the_row_unaccepted veral-verify/src/evidence.rs '&& same("spec", &row.spec_hash)' '&& (true || same("spec", &row.spec_hash))'
rule_demo verifyd-backs-requirements r126_a_hand_edit_of_any_field_that_the_event_backs_makes_the_row_unaccepted veral-verify/src/evidence.rs '&& same("requirements", &digest_map(&row.requirements))' '&& (true || same("requirements", &digest_map(&row.requirements)))'
rule_demo verifyd-backs-terms r126_a_hand_edit_of_any_field_that_the_event_backs_makes_the_row_unaccepted veral-verify/src/evidence.rs '&& same("terms", &digest_map(&row.terms))' '&& (true || same("terms", &digest_map(&row.terms)))'
rule_demo verifyd-backs-test-ids r126_a_lock_row_that_no_acceptance_event_backs_is_unaccepted veral-verify/src/evidence.rs '&& same("test_ids", &digest_ids(&row.test_ids))' '&& (true || same("test_ids", &digest_ids(&row.test_ids)))'
rule_demo verifyd-backs-red-kind seeded_12_hand_edited_lock_row veral-verify/src/evidence.rs '&& event.red_kind.as_ref() == Some(&row.red_kind)' '&& (true || event.red_kind.as_ref() == Some(&row.red_kind))'
rule_demo verifyd-backs-accepted-by r126_a_hand_edit_of_any_field_that_the_event_backs_makes_the_row_unaccepted veral-verify/src/evidence.rs '&& event.accepted_by.as_deref() == Some(row.accepted_by.as_str())' '&& (true || event.accepted_by.as_deref() == Some(row.accepted_by.as_str()))'
rule_demo verifyd-reason-no-file r81_a_scenario_with_no_scenario_file_is_no_file_and_its_lock_row_is_an_orphan veral-verify/src/verify.rs 'pair.reasons.push("no-file");' 'pair.reasons.push("unaccepted");'
rule_demo verifyd-reason-unaccepted r128_a_real_file_with_no_lock_row_is_unaccepted veral-verify/src/verify.rs 'if !backed {' 'if false && !backed {'
rule_demo verifyd-reason-stub r82_a_scenario_file_that_holds_the_stub_marker_is_a_stub veral-verify/src/verify.rs 'pair.reasons.push("stub");' 'pair.reasons.push("unaccepted");'
rule_demo verifyd-reason-stale-scenario r55_a_scenario_whose_pin_differs_from_its_row_is_stale_scenario veral-verify/src/verify.rs 'if row.scenario_pin != scenario.pin() {' 'if false && row.scenario_pin != scenario.pin() {'
rule_demo verifyd-reason-stale-terms r56_r118_a_changed_requirement_or_a_changed_term_one_hop_away_is_stale_requirement veral-verify/src/verify.rs '|| &row.terms != terms {' '|| (false && &row.terms != terms) {'
rule_demo verifyd-reason-judge-extra r11_a_test_id_under_the_segment_that_the_row_does_not_hold_is_judge_changed veral-verify/src/verify.rs 'if row.test_file_hash != file_hash || extra {' 'if row.test_file_hash != file_hash || (false && extra) {'
rule_demo verifyd-reason-judge-file r54_a_scenario_file_that_differs_from_its_row_is_judge_changed veral-verify/src/verify.rs 'if row.test_file_hash != file_hash || extra {' 'if (false && row.test_file_hash != file_hash) || extra {'
rule_demo verifyd-reason-harness-root r53_r140_a_changed_harness_or_a_changed_config_item_is_harness_changed veral-verify/src/verify.rs '|| row.root_hash != setup.root.hash' '|| (false && row.root_hash != setup.root.hash)'
rule_demo verifyd-reason-harness-spec r53_r140_a_changed_harness_or_a_changed_config_item_is_harness_changed veral-verify/src/verify.rs '|| row.spec_hash != setup.spec.hash' '|| (false && row.spec_hash != setup.spec.hash)'
rule_demo verifyd-reason-failing r83_a_failing_claimed_test_is_a_hole veral-verify/src/verify.rs '(Seen::Fail, "failing"),' '(Seen::Fail, "x-failing"),'
rule_demo verifyd-reason-skipped r16_r84_a_skipped_claimed_test_is_a_hole_and_never_a_pass veral-verify/src/verify.rs '(Seen::Skip, "skipped"),' '(Seen::Skip, "x-skipped"),'
rule_demo verifyd-reason-not-run r10_r18_a_recorded_test_id_that_did_not_run_is_not_run veral-verify/src/verify.rs '(Seen::Absent, "not-run"),' '(Seen::Absent, "x-not-run"),'
rule_demo verifyd-reason-undecided r134_records_of_one_tree_that_disagree_on_a_claimed_test_make_it_undecided veral-verify/src/verify.rs '(Seen::Undecided, "undecided"),' '(Seen::Undecided, "x-undecided"),'
rule_demo verifyd-reason-order r13_r154_a_failing_test_and_a_skipped_test_give_failing_then_skipped_once_each veral-verify/src/verify.rs '(Seen::Fail, "failing"),' '(Seen::Skip, "skipped"), (Seen::Fail, "failing"),'
rule_demo verifyd-reason-unproven r68_r69_r95_a_new_root_needs_red_and_an_existing_root_counts_the_back_filled_tests veral-verify/src/verify.rs 'if setup.root.origin == "new" &&' 'if false && setup.root.origin == "new" &&'
rule_demo verifyd-waived-hash r22_r23_a_waiver_that_the_row_holds_is_waived_and_a_waiver_added_later_is_stale_requirement veral-verify/src/verify.rs '&& each.requirements == hashes.requirements' '&& (true || each.requirements == hashes.requirements)'
rule_demo verifyd-waived-all r22_r23_a_scenario_is_waived_only_when_every_approved_requirement_it_verifies_is_waived veral-verify/src/verify.rs '.all(|id| view.compiled.item("Requirement", id).is_some_and(is_waived))' '.any(|id| view.compiled.item("Requirement", id).is_some_and(is_waived))'
rule_demo verifyd-draft r15_a_scenario_of_a_draft_requirement_is_reported_and_never_counted_in_the_exit_code veral-verify/src/verify.rs 'gating: !approved.is_empty(),' 'gating: true,'
rule_demo verifyd-records-tree r133_verify_reads_only_the_records_of_the_tree_it_sees_now veral-verify/src/verify.rs 'if record.tree_fingerprint != tree {' 'if false && record.tree_fingerprint != tree {'
rule_demo verifyd-exit-strict r27_r28_r29_r77_the_exit_codes_of_strict_and_non_strict_mode veral-verify/src/verify.rs '|| (request.strict && hole > 0)' '|| (false && request.strict && hole > 0)'
rule_demo verifyd-exit-findings r27_r28_r29_r77_the_exit_codes_of_strict_and_non_strict_mode veral-verify/src/verify.rs 'orphans + duplicates > 0 ||' '(false && orphans + duplicates > 0) ||'
rule_demo verifyd-orphan-row r81_a_scenario_with_no_scenario_file_is_no_file_and_its_lock_row_is_an_orphan veral-verify/src/verify.rs 'if !scanned.claims.contains_key(&row.scenario) {' 'if false && !scanned.claims.contains_key(&row.scenario) {'
rule_demo verifyd-orphan-stray r4_a_segment_of_a_scenario_with_no_scenario_file_is_an_orphan veral-verify/src/verify.rs 'token.filter(|each| spec_tokens.contains(each))' 'token.filter(|each| false && spec_tokens.contains(each))'
rule_demo verifyd-test-twice r25_one_test_id_that_appears_twice_is_a_duplicate veral-verify/src/verify.rs '.filter(|(_, number)| *number > 1)' '.filter(|(_, number)| *number > 2)'
rule_demo verifyd-ignore-in-file r144_r137_the_verdict_file_holds_only_ids_hashes_state_names_and_counts_and_the_ignore_list_is_printed veral-verify/src/verify.rs 'print.extend(report.after_pairs.iter().cloned());' 'print.extend(report.after_pairs.iter().cloned()); file.extend(report.after_pairs.iter().cloned());'
rule_demo verifyd-header-mismatch r3_r85_a_header_that_names_another_spec_is_a_header_mismatch_orphan_and_never_a_claim veral-verify/src/scenario_files.rs 'if spec != setup.root.spec {' 'if false && spec != setup.root.spec {'
rule_demo verifyd-unknown-scenario r3_r85_a_header_that_disagrees_with_its_path_or_names_an_unknown_scenario_is_an_orphan veral-verify/src/scenario_files.rs '} else if !tokens.contains_key(&id) {' '} else if false && !tokens.contains_key(&id) {'
rule_demo verifyd-two-files r24_two_scenario_files_that_claim_one_scenario_are_a_duplicate veral-verify/src/scenario_files.rs 'if canonical.contains_key(&id) {' 'if false && canonical.contains_key(&id) {'

# the refusals of the gate, of the first accept checks, of the options and of accept.
# Not demoed because no test asserts the refusal's text: the config folder not inside the repository (gate.rs fingerprint_at), the
# scenario file not inside the repository (check_red_file), each sub-check of check_commit_name (empty, leading `-`, characters
# outside the set), "the commit is not in <repo>".
rule_demo verifyd-already-there r153_a_folder_that_the_accept_did_not_make_is_never_removed_even_at_the_name_it_would_use veral-verify/src/gate.rs 'std::fs::create_dir(&wanted)' 'std::fs::create_dir_all(&wanted)'
rule_demo verifyd-approval-empty r60_an_approval_reference_is_one_word_and_not_empty veral-verify/src/accept.rs 'if approval.is_empty() || approval.chars().any(char::is_whitespace) {' 'if approval.chars().any(char::is_whitespace) {'
rule_demo verifyd-approval-space r60_an_approval_reference_is_one_word_and_not_empty veral-verify/src/accept.rs 'if approval.is_empty() || approval.chars().any(char::is_whitespace) {' 'if approval.is_empty() {'
rule_demo verifyd-waiver-first r60_a_waiver_in_a_requirement_needs_an_approval_reference_at_the_first_accept_too veral-verify/src/accept.rs '        None if scenario' '        None if false && scenario'
rule_demo verifyd-red-file-hash r63_a_red_run_is_of_the_current_file_so_a_scenario_file_that_differs_at_the_red_commit_is_refused veral-verify/src/gate.rs 'if at_red != claimed_hash {' 'if false && at_red != claimed_hash {'
rule_demo verifyd-red-file-absent r63_a_scenario_file_that_is_not_in_the_red_commit_is_refused veral-verify/src/gate.rs 'if !blob.status.success() {' 'if false && !blob.status.success() {'
rule_demo verifyd-repo-needed r63_the_red_kind_tdd_needs_the_repository_of_the_red_commit veral-verify/src/accept.rs 'let repo = request.repo.ok_or_else(|| {' 'let repo = request.repo.or(Some(Path::new(""))).ok_or_else(|| {'
rule_demo verifyd-backs-no-ids r9_r12_a_lock_row_with_no_test_id_is_not_backed_even_when_its_event_says_the_same veral-verify/src/evidence.rs '&& !row.test_ids.is_empty()' '&& (true || !row.test_ids.is_empty())'
rule_demo verifyd-misnamed r46_a_record_file_whose_name_does_not_match_its_run_id_is_named_in_the_print veral-verify/src/verify.rs 'if !records.misnamed.is_empty() {' 'if false && !records.misnamed.is_empty() {'
rule_demo verifyd-event-digests r8_r99_an_event_with_no_record_digest_or_an_empty_accepted_by_is_refused veral-verify/src/event.rs 'if self.record_digests.is_empty() {' 'if false && self.record_digests.is_empty() {'
rule_demo verifyd-event-accepted-by r8_r99_an_event_with_no_record_digest_or_an_empty_accepted_by_is_refused veral-verify/src/event.rs 'if accepted_by.is_empty() {' 'if false && accepted_by.is_empty() {'
rule_demo verifyd-git-hooks r148_the_hooks_of_the_repository_do_not_run_when_the_temporary_worktree_is_made veral-verify/src/gate.rs '.args(["-c", "core.hooksPath=/dev/null"])' '.args(["-c", "core.quotePath=true"])'
rule_demo verifyd-git-path r148_a_relative_entry_of_the_path_is_never_used_to_find_git veral-verify/src/gate.rs '.filter(|folder| folder.is_absolute())' '.filter(|folder| folder.is_absolute() || true)'
rule_demo verifyd-opt-twice r126_r148_the_options_of_a_command_are_refused_when_repeated_valueless_unknown_or_missing veral-verify/src/cli.rs 'if found.iter().any(|(name, _)| *name == word) {' 'if false && found.iter().any(|(name, _)| *name == word) {'
rule_demo verifyd-opt-value r126_r148_the_options_of_a_command_are_refused_when_repeated_valueless_unknown_or_missing veral-verify/src/cli.rs '.ok_or_else(|| Refusal::new(format!("the option `{word}` needs a value")))?,' '.unwrap_or(&""),'
rule_demo verifyd-opt-unknown r126_r148_the_options_of_a_command_are_refused_when_repeated_valueless_unknown_or_missing veral-verify/src/cli.rs 'if !takes_value && !flags.contains(&word) {' 'if false && !takes_value && !flags.contains(&word) {'
rule_demo verifyd-lock-folder r126_r142_an_accept_into_a_lock_folder_that_is_not_there_is_refused_and_writes_nothing veral-verify/src/accept.rs 'if !request.lock_folder.is_dir() {' 'if false && !request.lock_folder.is_dir() {'
rule_demo verifyd-no-accepted r97_a_harness_accept_of_a_root_with_no_accepted_scenario_is_refused veral-verify/src/accept.rs 'if lock.rows().is_empty() {' 'if false && lock.rows().is_empty() {'
rule_demo verifyd-tdd-commit r63_the_red_kind_tdd_with_a_red_record_and_no_red_commit_is_refused veral-verify/src/accept.rs '(RedKind::Tdd, Some(_), None) => {' '(RedKind::Tdd, Some(_), None) if false => {'
shell_rule_demo verifyd-scenario-gone r97_a_harness_accept_refuses_the_whole_root_when_a_scenario_is_gone_from_the_spec_or_has_no_file "sedi -e 's/let item = compiled\$/let Some(item) = compiled/' -e 's/[.]ok_or_else(|| not_so(.is not in the spec any more.))?;/ else { continue };/' veral-verify/src/accept.rs"
rule_demo verifyd-harness-terms r97_a_harness_accept_refuses_the_whole_root_when_a_term_of_a_scenario_changed_in_the_spec veral-verify/src/accept.rs '|| hashes.terms != old.terms' '|| (false && hashes.terms != old.terms)'
rule_demo verifyd-seed-harness-hash seeded_11_removed_harness_line veral-verify/src/verify.rs 'if row.harness_hash != view.harness' 'if (false && row.harness_hash != view.harness)'
rule_demo verifyd-seed-stale-req seeded_14_requirement_loosened_under_a_bound_scenario veral-verify/src/verify.rs 'if &row.requirements != requirements || &row.terms != terms {' 'if (false && &row.requirements != requirements) || &row.terms != terms {'
rule_demo verifyd-judge-verify seeded_15_non_zero_exit_with_all_claimed_tests_passing veral-verify/src/verify.rs 'judge(&record.tests, record.exit_code, &is_claimed)' 'judge(&record.tests, 0, &is_claimed)'
rule_demo verifyd-judge-run r44_a_run_with_no_claimed_test_is_invalid veral-verify/src/run.rs 'let judgement = judge(&tests, exit_code, &is_claimed).map_err(invalid_run)?;' 'let judgement = judge(&tests, exit_code, &|id: &str| is_claimed(id) || true).map_err(invalid_run)?;'
rule_demo verifyd-commit-name r148_a_red_commit_that_is_not_a_plain_commit_name_is_refused veral-verify/src/gate.rs "if commit.is_empty() || commit.starts_with('-') || !plain {" "if commit.is_empty() || !plain {"
rule_demo verifyd-commit-absent r63_a_red_commit_that_is_not_in_the_repository_is_refused veral-verify/src/gate.rs 'if !found.status.success() {' 'if false && !found.status.success() {'

# more refusals: the rules that no demo held, and the result paths that `run` refuses.
rule_demo verifyd-no-prune r153_a_tdd_accept_leaves_the_record_of_another_worktree_whose_folder_is_away veral-verify/src/gate.rs 'self.removed = true;' 'self.removed = true; let _ = git(self.repo, &["worktree", "prune"]);'
rule_demo verifyd-run-words r148_run_refuses_an_unknown_option_or_a_stray_word_before_the_dashes_and_does_nothing veral-verify/src/cli.rs 'let found = options(&rest[..end], &["--run-id"], &[])?;' 'let found = options(&rest[..end], &["--run-id"], &[]).unwrap_or_default();'
rule_demo verifyd-by-accept r126_r148_the_options_of_a_command_are_refused_when_repeated_valueless_unknown_or_missing veral-verify/src/cli.rs 'option_of(&found, "--by").ok_or_else(|| Refusal::new("accept: --by is needed"))?;' 'option_of(&found, "--by").unwrap_or("x");'
rule_demo verifyd-by-harness r126_r148_the_options_of_a_command_are_refused_when_repeated_valueless_unknown_or_missing veral-verify/src/cli.rs 'option_of(&found, "--by").ok_or_else(|| Refusal::new("accept-harness: --by is needed"))?;' 'option_of(&found, "--by").unwrap_or("x");'
rule_demo verifyd-keeps-records r38_a_result_path_that_is_or_holds_the_record_folder_is_refused_and_nothing_is_deleted_or_started veral-verify/src/run.rs 'match goes_with(&removed, kept) {' 'match goes_with(&removed, kept).map(|hit| hit && what != "record folder") {'
rule_demo verifyd-keeps-config r38_a_result_path_that_is_or_holds_the_config_file_is_refused_and_nothing_is_deleted_or_started veral-verify/src/run.rs 'match goes_with(&removed, kept) {' 'match goes_with(&removed, kept).map(|hit| hit && what != "config file") {'
rule_demo verifyd-keeps-locks r38_a_result_path_that_is_or_holds_a_lock_folder_is_refused_and_nothing_is_deleted_or_started veral-verify/src/run.rs 'Ok(named && kind)' 'Ok(named && kind && false)'
rule_demo verifyd-keeps-git r38_a_result_path_that_is_git_or_inside_it_is_refused_and_nothing_is_deleted_or_started veral-verify/src/run.rs 'eq_ignore_ascii_case(".git")' 'eq_ignore_ascii_case(".not-git")'
rule_demo verifyd-lock-name-case r38_a_lock_or_event_file_is_known_whatever_the_letter_case_of_its_name veral-verify/src/run.rs '.map(|name| name.to_string_lossy().to_ascii_lowercase())' '.map(|name| name.to_string_lossy().into_owned())'
rule_demo verifyd-same-object r38_a_result_path_in_another_letter_case_than_the_record_folder_or_config_file_is_refused veral-verify/src/run.rs '.any(|step| object_of(step) == object);' '.any(|step| step == removed);'
rule_demo verifyd-told-apart r38_a_record_folder_whose_place_cannot_be_told_refuses_the_run_and_nothing_is_deleted_or_started veral-verify/src/run.rs 'None => return Err(refused(&format!("cannot be told apart from the {what}"))),' 'None => {}'
rule_demo verifyd-searched r38_a_result_folder_that_cannot_be_searched_refuses_the_run_and_nothing_is_deleted_or_started veral-verify/src/run.rs 'Err(error) => Err(refused(&format!("cannot be searched for lock files ({error})"))),' 'Err(_) => Ok(()),'

if [ "$dry" = 1 ]; then
  # --dry-run must not pass by checking nothing: as many lines were checked as there are lines that call a demo function
  call_lines=$(grep -cE '^(rule_demo|shell_rule_demo) ' "$root/scripts/breach-demos.sh" || true)
  if [ "$lines_checked" = "$call_lines" ] && [ "$lines_checked" -gt 0 ]; then
    printf 'dry run: the arguments of all %s demo lines were checked; no demo was run\n' "$lines_checked"
    finish 0
  fi
  echo "breach-demos.sh --dry-run: $lines_checked of the $call_lines demo lines were checked (a function that skips its check?)" >&2
  finish 1
fi
printf '\n%s demos caught, %s not caught\n' "$caught" "$missed"
# no selection may pass on zero demos
[ $((caught + missed)) -gt 0 ] || { echo "NO DEMO RAN: this run checked nothing, so it is a failure" >&2; finish 1; }
clean_end=1 # the end is the result: exit 0 when no demo was missed, 1 when one was (said above)
[ "$missed" = 0 ]
