//! The outcome layer: the ownership rules, the
//! gate `every g has f = v`, the placeholder lint, `summary`, `rank` with its tiers, the derived priority in `veral show`, and the
//! worked example. The valid set is `tests/fixtures/outcome/valid.veral`; each fault is that set with one edit (an edit whose
//! text is not in the set fails the test, so no edit passes by changing nothing).
//!
//! Every why and evidence in the fixtures is a `SAMPLE:` text or a `TODO(someone)` placeholder, never a reason.
use std::path::{Path, PathBuf};
use std::process::Command;
use veral_core::model::{Presence, parse_schema};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/veral-core/tests/fixtures/outcome");
const EXAMPLES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/veral-core/examples");

struct Run {
    code: i32,
    out: String,
    err: String,
}

fn run_in(dir: &Path, args: &[&str]) -> Run {
    let output = Command::new(env!("CARGO_BIN_EXE_veral"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("the veral program starts");
    Run {
        code: output.status.code().expect("the program ends with an exit code"),
        out: String::from_utf8(output.stdout).expect("stdout is text"),
        err: String::from_utf8(output.stderr).expect("stderr is text"),
    }
}

fn read(name: &str) -> String {
    std::fs::read_to_string(format!("{FIXTURES}/{name}"))
        .unwrap_or_else(|error| panic!("cannot read {name}: {error}"))
}

/// The schema the crate ships, `examples/schema.veral`.
fn shipped_schema() -> String {
    std::fs::read_to_string(format!("{EXAMPLES}/schema.veral")).expect("the shipped schema is there")
}

fn folder(test: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("veral-outcome")
        .join(test);
    std::fs::create_dir_all(&dir).expect("the temporary folder is made");
    for (name, text) in files {
        std::fs::write(dir.join(name), text).expect("a file is written");
    }
    dir
}

/// `veral <verb> schema.veral people.veral data.veral` on the outcome schema, the people file and the valid set with these edits.
fn edited(test: &str, verb: &str, edits: &[(&str, &str)]) -> Run {
    let mut data = read("valid.veral");
    for (from, to) in edits {
        assert!(data.contains(from), "the valid set has no `{from}` to edit");
        data = data.replacen(from, to, 1);
    }
    let dir = folder(
        test,
        &[
            ("schema.veral", &shipped_schema()),
            ("people.veral", &read("people.veral")),
            ("data.veral", &data),
        ],
    );
    run_in(&dir, &[verb, "schema.veral", "people.veral", "data.veral"])
}

/// `veral <verb> schema.veral data.veral` on these two texts.
fn on_texts(test: &str, verb: &str, schema: &str, data: &str) -> Run {
    let dir = folder(test, &[("schema.veral", schema), ("data.veral", data)]);
    run_in(&dir, &[verb, "schema.veral", "data.veral"])
}

/// A run that failed with exactly these sentences, one problem for each.
fn assert_faults(run: &Run, sentences: &[&str]) {
    assert_eq!(run.code, 1, "stdout: {}\nstderr: {}", run.out, run.err);
    assert_eq!(run.out, "");
    for sentence in sentences {
        assert!(run.err.contains(sentence), "want `{sentence}` in:\n{}", run.err);
    }
    let end = format!("{} in 1 file.\n", problems(sentences.len()));
    assert!(
        run.err.ends_with(&end),
        "want `{end}` at the end of:\n{}",
        run.err
    );
}

fn problems(count: usize) -> String {
    if count == 1 {
        "1 problem".to_string()
    } else {
        format!("{count} problems")
    }
}

/// A quoted line of a fault, line numbers of two digits, the text at column 5.
fn quoted(line: usize, text: &str) -> String {
    format!("  {line:>2} |     {text}")
}

/// The `^` marks under such a line: from column 5, as long as the text.
fn marks(text: &str) -> String {
    format!("     |     {}", "^".repeat(text.chars().count()))
}

// ---- the valid set and the pass message ----

#[test]
fn the_valid_set_covers_every_standing_and_passes_with_the_outcome_line() {
    let run = edited("pass", "check", &[]);
    assert_eq!(run.code, 0, "{}", run.err);
    let want = "structure ok: 10 items in 2 files (1 Term, 2 Requirement, 1 Person, 6 Outcome)\n\
                Outcome by standing: 1 unwritten, 1 proposed, 1 held, 2 adopted, 1 retired\n\
                checked:      well-formed; references resolve; ids match their patterns; 6 if-then rules; 1 slot table; 1 referenced-by rule; 1 gate rule; 1 rank table\n\
                not checked:  requirements agreeing with each other; slot text matching the glossary; scenarios fitting their requirement; meaning per pattern\n";
    assert_eq!(run.out, want);
    assert_eq!(run.err, "");
}

#[test]
fn the_summary_line_lists_values_in_enum_order_leaves_zeros_out_and_says_none_for_no_instance() {
    let schema = "enum St: a | b | c\nclass Out\n    id  identifier\n    st  St\nclass Other\n    id  identifier\nsummary Out by st\n";
    let run = on_texts(
        "summary_order",
        "check",
        schema,
        "Out o3\n    st  c\nOut o1\n    st  a\nOut o2\n    st  c\nOther x\n",
    );
    assert_eq!(run.code, 0, "{}", run.err);
    assert!(
        run.out.starts_with(
            "structure ok: 4 items in 1 file (3 Out, 1 Other)\nOut by st: 1 a, 2 c\nchecked:      "
        ),
        "{}",
        run.out
    );
    let run = on_texts("summary_none", "check", schema, "Other x\n");
    assert_eq!(run.code, 0, "{}", run.err);
    assert!(run.out.contains("\nOut by st: none\n"), "{}", run.out);
}

#[test]
fn a_schema_with_no_summary_prints_no_summary_line() {
    let run = on_texts(
        "no_summary",
        "check",
        "class Out\n    id  identifier\n",
        "Out o1\n",
    );
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(run.out.lines().count(), 3, "{}", run.out);
}

#[test]
fn a_summary_needs_a_class_and_an_enum_field_of_it() {
    let base =
        "enum St: a | b\nclass Out\n    id    identifier\n    st    St\n    note  text\nsummary Out by st\n";
    let data = "Out o1\n    st    a\n    note  x\n";
    let locs = ["6:9", "6:16", "6:16", "6:16"];
    for (case, (from, to, sentence)) in [
        (
            "summary Out by st",
            "summary Nope by st",
            "No class is called `Nope`.",
        ),
        (
            "summary Out by st",
            "summary Out by zz",
            "The class Out has no field called `zz`.",
        ),
        (
            "summary Out by st",
            "summary Out by note",
            "The field `note` of Out is not an enum, so a summary cannot go by it.",
        ),
        (
            "    st    St\n",
            "    st?   St\n",
            "The field `st` of Out is not a single required value, so a summary cannot go by it.",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let run = on_texts("summary_static", "check", &base.replace(from, to), data);
        assert_eq!(run.code, 1, "{}", run.err);
        assert!(run.err.contains(sentence), "want `{sentence}` in:\n{}", run.err);
        let at = format!("schema.veral:{}\n", locs[case]);
        assert!(run.err.contains(&at), "want `{at}` in:\n{}", run.err);
    }
}

// ---- the ownership rules ----

#[test]
fn the_ownership_rules_an_adopted_outcome_names_a_person_and_the_others_name_none() {
    let run = edited(
        "own_adopted",
        "check",
        &[("    adopted_by p-a\n    evidence", "    evidence")],
    );
    assert_faults(
        &run,
        &["Outcome O-1 breaks a rule: its standing is adopted but it has no adopted_by."],
    );
    for (id, standing, written_by) in [
        ("O-3", "proposed", "agent"),
        ("O-4", "held", "human"),
        ("O-5", "unwritten", "agent"),
    ] {
        let from = format!("    standing   {standing}\n    written_by {written_by}\n");
        let to = format!("{from}    adopted_by p-a\n");
        let run = edited("own_none", "check", &[(&from, &to)]);
        let sentence = format!(
            "Outcome {id} breaks a rule: its standing is {standing}, so it must have no `adopted_by` line."
        );
        assert_faults(&run, &[&sentence]);
    }
}

// ---- an adopted outcome that nothing serves is a lint finding, not a check fault (SPEC.md section 13, O30 to O33) ----

const NOT_SERVED: &str = "the outcome is adopted, but no requirement serves it. Add a `serves` line for it to a requirement, or change its standing.";

#[test]
fn an_adopted_outcome_that_no_requirement_serves_passes_check_and_is_a_lint_finding() {
    // was: a `rule-failed` fault of the rule `referenced by Requirement.serves`, removed from the shipped schema
    let edits = [("    serves     O-2\n", "")];
    let checked = edited("served_check", "check", &edits);
    assert_eq!(checked.code, 0, "stderr: {}", checked.err);
    // O-2 has its header on line 16 of the valid set
    let linted = edited("served_lint", "lint", &edits);
    assert!(
        linted
            .out
            .contains(&format!("data.veral:16: O-2: {NOT_SERVED}\n")),
        "stdout: {}",
        linted.out
    );
    assert_eq!(
        linted.out.matches("no requirement serves it").count(),
        1,
        "{}",
        linted.out
    );
    assert!(
        linted.out.ends_with(" and 2 adopted outcomes.\n"),
        "{}",
        linted.out
    );
    assert_eq!(linted.code, 1);
}

#[test]
fn lint_does_not_report_an_adopted_outcome_that_is_served_even_by_a_draft_or_an_outcome_that_is_not_adopted()
{
    // O-2 loses R-1's `serves` and gains R-2's (a draft); O-3 and O-4 (proposed, held) are then served by nothing
    let run = edited(
        "served_ok",
        "lint",
        &[
            ("    serves     O-2\n", ""),
            ("    serves     O-3\n", "    serves     O-2\n"),
            ("    serves     O-4\n", ""),
        ],
    );
    assert!(
        !run.out.contains("no requirement serves it"),
        "stdout: {}",
        run.out
    );
    assert!(run.out.ends_with(" and 2 adopted outcomes.\n"), "{}", run.out);
}

#[test]
fn the_referenced_rule_reads_with_and_without_its_or_part() {
    let text = "class A\n    id identifier\n    f? text\nclass B\n    id identifier\n    g? A\n\
                rule A: if f = x then referenced by B.g or f not empty\nrule A: if f = y then referenced by B.g\n";
    let model = parse_schema("two.veral", text).expect("the schema reads");
    assert_eq!(model.referenced_rules.len(), 2);
    assert_eq!(model.referenced_rules[0].escape_field.as_deref(), Some("f"));
    assert_eq!(model.referenced_rules[1].escape_field, None);
    assert_eq!(model.referenced_rules[1].other_class, "B");
    assert_eq!(model.referenced_rules[1].other_field, "g");
    let both = "rule A: if f = x then referenced by B.g or f not empty extra\n";
    let error = parse_schema(
        "x.veral",
        &text.replace("rule A: if f = x then referenced by B.g or f not empty\n", both),
    )
    .expect_err("a word after the rule");
    assert!(
        error.to_string().contains("Nothing may follow `not empty`."),
        "{error}"
    );
    let short = parse_schema(
        "y.veral",
        &text.replace(
            "rule A: if f = y then referenced by B.g\n",
            "rule A: if f = y then referenced by B.g or\n",
        ),
    )
    .expect_err("an or with no field");
    assert!(error_says(&short, "The rule ends too soon."), "{short}");
}

fn error_says(error: &veral_core::model::ParseError, sentence: &str) -> bool {
    error.to_string().contains(sentence)
}

// ---- the gate ----

const ORDERS: &str = "enum Phase: open | done\nenum Flag: ok | bad\nclass Item\n    id     identifier\n    state  Flag\n\
                      class Order\n    id      identifier\n    phase   Phase\n    covers+ Item\n\
                      rule Order: if phase = done then every covers has state = ok\n";
const TASKS: &str = "enum Stage: draft | live\nenum Review: pending | signed\nclass Doc\n    id      identifier\n    review  Review\n\
                     class Task\n    id      identifier\n    stage   Stage\n    needs*  Doc\n\
                     rule Task: if stage = live then every needs has review = signed\n";

#[test]
fn the_gate_names_the_status_line_and_the_serves_line_of_the_outcome_that_is_not_adopted() {
    let run = edited(
        "gate_fail",
        "check",
        &[(
            "    serves     O-2\n\nRequirement R-2",
            "    serves     O-2\n    serves     O-3\n\nRequirement R-2",
        )],
    );
    assert_faults(
        &run,
        &["Requirement R-1 is approved, so every outcome it serves must be adopted; O-3 is proposed."],
    );
    assert!(run.err.contains("  data.veral:47:5\n"), "{}", run.err);
    for (line, text) in [(47, "status     approved"), (52, "serves     O-3")] {
        let want = format!("{}\n{}\n", quoted(line, text), marks(text));
        assert!(run.err.contains(&want), "want `{want}` in:\n{}", run.err);
    }
    assert!(run.err.contains("The rule (schema line 66):\n      if status = approved then every serves has standing = adopted\n"), "{}", run.err);
    assert!(
        run.err.contains("Set `standing` of O-3 to `adopted`, remove the `serves` line for O-3, or set `status` to one of: draft, retired."),
        "{}",
        run.err
    );
}

#[test]
fn the_gate_gives_one_fault_for_each_outcome_that_is_not_adopted() {
    let run = edited(
        "gate_two",
        "check",
        &[(
            "    serves     O-2\n\nRequirement R-2",
            "    serves     O-2\n    serves     O-3\n    serves     O-4\n    serves     O-5\n\nRequirement R-2",
        )],
    );
    assert_faults(
        &run,
        &[
            "every outcome it serves must be adopted; O-3 is proposed.",
            "every outcome it serves must be adopted; O-4 is held.",
            "every outcome it serves must be adopted; O-5 is unwritten.",
        ],
    );
}

#[test]
fn the_gate_does_not_ask_when_the_condition_is_false_so_a_draft_serves_what_it_likes() {
    // R-2 of the valid set is a draft and serves a proposed and a held outcome
    let run = edited("gate_draft", "check", &[]);
    assert_eq!(run.code, 0, "{}", run.err);
}

#[test]
fn the_gate_holds_for_a_pair_of_classes_that_is_not_the_outcome_pair() {
    let pass = on_texts(
        "gate_orders_pass",
        "check",
        ORDERS,
        "Item i-1\n    state  ok\nItem i-2\n    state  bad\nOrder o-1\n    phase  done\n    covers i-1\nOrder o-2\n    phase  open\n    covers i-2\n",
    );
    assert_eq!(pass.code, 0, "{}", pass.err);
    let fail = on_texts(
        "gate_orders_fail",
        "check",
        ORDERS,
        "Item i-1\n    state  ok\nItem i-2\n    state  bad\nOrder o-1\n    phase  done\n    covers i-1\n    covers i-2\n",
    );
    assert_faults(
        &fail,
        &["Order o-1 is done, so every item it covers must be ok; i-2 is bad."],
    );
    assert!(fail.err.contains("  8 |     covers i-2\n"), "{}", fail.err);
    assert!(fail.err.contains("  6 |     phase  done\n"), "{}", fail.err);
}

#[test]
fn the_gate_holds_for_a_second_pair_with_a_field_that_may_be_empty() {
    let pass = on_texts(
        "gate_tasks_pass",
        "check",
        TASKS,
        "Doc d-1\n    review  signed\nTask t-1\n    stage  live\n    needs  d-1\nTask t-2\n    stage  live\n",
    );
    assert_eq!(
        pass.code, 0,
        "a task that needs nothing has nothing to gate: {}",
        pass.err
    );
    let fail = on_texts(
        "gate_tasks_fail",
        "check",
        TASKS,
        "Doc d-1\n    review  pending\nTask t-1\n    stage  live\n    needs  d-1\n",
    );
    assert_faults(
        &fail,
        &["Task t-1 is live, so every doc it needs must be signed; d-1 is pending."],
    );
}

#[test]
fn the_gate_leaves_a_reference_that_resolves_to_nothing_to_the_unknown_term_check() {
    let run = on_texts(
        "gate_unknown",
        "check",
        TASKS,
        "Task t-1\n    stage  live\n    needs  d-9\n",
    );
    assert_faults(&run, &["No Doc is called `d-9`."]);
    assert!(!run.err.contains("must be signed"), "{}", run.err);
}

#[test]
fn each_static_check_of_the_gate_has_its_message() {
    let with_note = ORDERS.replace("    state  Flag\n", "    state  Flag\n    note   text\n");
    let locs = [
        "10:16", "10:24", "10:40", "10:40", "10:51", "11:51", "10:59", "10:51",
    ];
    for (case, (schema, from, to, sentence)) in [
        (
            ORDERS.to_string(),
            "if phase = done",
            "if nope = done",
            "The class Order has no field called `nope`.",
        ),
        (
            ORDERS.to_string(),
            "if phase = done",
            "if phase = zzz",
            "`zzz` is not a value of Phase.",
        ),
        (
            ORDERS.to_string(),
            "every covers has",
            "every nope has",
            "The class Order has no field called `nope`.",
        ),
        (
            ORDERS.to_string(),
            "every covers has",
            "every phase has",
            "The field `phase` of Order is not a reference, so a rule cannot go through it.",
        ),
        (
            ORDERS.to_string(),
            "has state = ok",
            "has nope = ok",
            "The class Item has no field called `nope`.",
        ),
        (
            with_note,
            "has state = ok",
            "has note = ok",
            "The field `note` of Item is not an enum, so a rule cannot ask for one of its values.",
        ),
        (
            ORDERS.to_string(),
            "state = ok",
            "state = zzz",
            "`zzz` is not a value of Flag.",
        ),
        (
            ORDERS.to_string(),
            "    state  Flag\n",
            "    state? Flag\n",
            "The field `state` of Item is not a single required value, so a rule cannot ask for it.",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let run = on_texts(
            "gate_static",
            "check",
            &schema.replace(from, to),
            "Order o-1\n    phase  open\n",
        );
        assert_eq!(run.code, 1, "{from} -> {to}: {}", run.err);
        assert!(
            run.err.contains(sentence),
            "{from} -> {to}: want `{sentence}` in:\n{}",
            run.err
        );
        let at = format!("schema.veral:{}\n", locs[case]);
        assert!(
            run.err.contains(&at),
            "{from} -> {to}: want `{at}` in:\n{}",
            run.err
        );
        assert_eq!(run.err.matches("error:").count(), 1, "{}", run.err);
    }
}

#[test]
fn the_gate_and_the_other_new_forms_read_into_the_model() {
    let model = parse_schema("schema.veral", &shipped_schema()).expect("the schema reads");
    assert_eq!(model.gate_rules.len(), 1);
    let gate = &model.gate_rules[0];
    assert_eq!(
        (gate.class.as_str(), gate.when_field.as_str(), gate.value.as_str()),
        ("Requirement", "status", "approved")
    );
    assert_eq!(
        (
            gate.ref_field.as_str(),
            gate.target_field.as_str(),
            gate.target_value.as_str()
        ),
        ("serves", "standing", "adopted")
    );
    assert_eq!(model.summaries.len(), 1);
    assert_eq!(
        (
            model.summaries[0].class.as_str(),
            model.summaries[0].by_field.as_str()
        ),
        ("Outcome", "standing")
    );
    assert_eq!(model.ranks.len(), 1);
    assert_eq!(model.ranks[0].allow, ["adopted", "proposed", "held"]);
    assert_eq!(model.ranks[0].require, ["adopted"]);
    assert_eq!(
        model
            .rules
            .iter()
            .filter(|rule| rule.presence == Presence::NotPlaceholder)
            .count(),
        2
    );
    let without = parse_schema("r.veral", "class T\n    id identifier\nrank T by f: allow a b\n")
        .expect("a rank with no require");
    assert_eq!(without.ranks[0].require, Vec::<String>::new());
}

#[test]
fn a_gate_is_told_by_its_eighth_word_so_a_field_may_still_be_called_every() {
    let model = parse_schema(
        "every.veral",
        "class T\n    id identifier\n    every? text\n    f? text\nrule T: if f = a then every not empty\nrule T: if f = a then every empty\n\
         rule T: if f = a then every g has h = v\n",
    )
    .expect("the schema reads");
    let seen: Vec<(&str, Presence)> = model
        .rules
        .iter()
        .map(|r| (r.then_field.as_str(), r.presence))
        .collect();
    assert_eq!(seen, [("every", Presence::NotEmpty), ("every", Presence::Empty)]);
    assert_eq!(model.gate_rules[0].ref_field, "g");
}

// ---- the placeholder lint ----

#[test]
fn an_adopted_outcome_whose_why_holds_a_placeholder_is_refused() {
    let run = edited(
        "todo_why",
        "check",
        &[(
            "    why        SAMPLE: a stated outcome A\n",
            "    why        TODO(someone): the why in your words\n",
        )],
    );
    let lines = [
        "error: rule-failed".to_string(),
        "  data.veral:11:5".to_string(),
        "  Outcome O-1 is adopted, so its `why` must be in someone's own words; it still holds a placeholder.".to_string(),
        String::new(),
        quoted(11, "standing   adopted"),
        marks("standing   adopted"),
        quoted(10, "why        TODO(someone): the why in your words"),
        marks("why        TODO(someone): the why in your words"),
        String::new(),
        "  The rule (schema line 74):".to_string(),
        "      if standing = adopted then why not placeholder".to_string(),
        "  Replace the placeholder in `why`, or set `standing` to one of: unwritten, proposed, held, retired.".to_string(),
        String::new(),
        "1 problem in 1 file.".to_string(),
    ];
    assert_eq!(run.code, 1);
    assert_eq!(run.err, format!("{}\n", lines.join("\n")));
}

#[test]
fn the_evidence_is_linted_too_and_an_absent_evidence_passes() {
    let run = edited(
        "todo_evidence",
        "check",
        &[(
            "evidence   SAMPLE: evidence A",
            "evidence   TODO(someone): the evidence",
        )],
    );
    assert_faults(
        &run,
        &[
            "Outcome O-1 is adopted, so its `evidence` must be in someone's own words; it still holds a placeholder.",
        ],
    );
    // O-2 is adopted and has no evidence line: the valid set passes
    assert_eq!(edited("todo_absent", "check", &[]).code, 0);
}

#[test]
fn the_marker_is_the_literal_todo_paren_and_only_an_adopted_outcome_is_linted() {
    let run = edited(
        "todo_word",
        "check",
        &[(
            "SAMPLE: a stated outcome A",
            "SAMPLE: a TODO list and a TODO( inside",
        )],
    );
    assert_eq!(run.code, 1, "TODO( inside the text is a placeholder: {}", run.err);
    let run = edited(
        "todo_word_plain",
        "check",
        &[("SAMPLE: a stated outcome A", "SAMPLE: a TODO list and todo(")],
    );
    assert_eq!(
        run.code, 0,
        "neither `TODO ` nor `todo(` is the marker: {}",
        run.err
    );
    // O-5 is unwritten and holds a placeholder in the valid set, which passes
    assert_eq!(edited("todo_unwritten", "check", &[]).code, 0);
}

#[test]
fn a_placeholder_on_a_continued_line_is_found() {
    let run = edited(
        "todo_continued",
        "check",
        &[(
            "    why        SAMPLE: a stated outcome A\n",
            "    why        SAMPLE: a stated\n        outcome TODO(someone): more\n",
        )],
    );
    assert_faults(&run, &["it still holds a placeholder."]);
}

// ---- rank ----

const RANK_BLOCK: &str = "rank Outcome\n    1  O-1\n    2  O-2 O-3\n    4  O-4\n";

#[test]
fn a_valid_rank_has_tiers_with_gaps_and_equal_outcomes_in_one_tier() {
    // O-2 and O-3 share tier 2: they are equal; tier 3 is skipped
    assert_eq!(edited("rank_ok", "check", &[]).code, 0);
}

#[test]
fn a_rank_with_no_tier_lines_is_refused_when_an_outcome_must_be_ranked() {
    let run = edited("rank_none", "check", &[(RANK_BLOCK, "")]);
    assert_faults(
        &run,
        &[
            "O-1 is adopted but sits in no tier of `rank Outcome`; add it to a tier line.",
            "O-2 is adopted but sits in no tier of `rank Outcome`; add it to a tier line.",
        ],
    );
    assert!(
        run.err.contains("  data.veral:9:1\n"),
        "the instance's header is marked: {}",
        run.err
    );
}

#[test]
fn an_outcome_that_must_be_ranked_and_sits_in_no_tier_is_refused() {
    let run = edited("rank_missing", "check", &[("    2  O-2 O-3\n", "    2  O-3\n")]);
    assert_faults(
        &run,
        &["O-2 is adopted but sits in no tier of `rank Outcome`; add it to a tier line."],
    );
}

#[test]
fn an_outcome_whose_standing_may_not_be_ranked_is_refused_with_what_to_do() {
    let run = edited("rank_retired", "check", &[("    4  O-4\n", "    4  O-4 O-6\n")]);
    assert_faults(
        &run,
        &["O-6 is retired, so it may not be ranked; remove it from its tier."],
    );
    assert!(
        run.err.contains("May be ranked: adopted, proposed, held."),
        "{}",
        run.err
    );
    let run = edited("rank_unwritten", "check", &[("    4  O-4\n", "    4  O-4 O-5\n")]);
    assert_faults(
        &run,
        &["O-5 is unwritten, so it may not be ranked; remove it from its tier."],
    );
}

#[test]
fn an_outcome_in_two_tiers_or_twice_in_one_is_refused() {
    let run = edited("rank_twice", "check", &[("    4  O-4\n", "    4  O-4 O-1\n")]);
    assert_faults(
        &run,
        &["O-1 appears twice in `rank Outcome` (tier 1 and tier 4); keep it in one tier."],
    );
    let run = edited(
        "rank_twice_same",
        "check",
        &[("    4  O-4\n", "    4  O-4 O-4\n")],
    );
    assert_faults(
        &run,
        &["O-4 appears twice in `rank Outcome` (tier 4 and tier 4); keep it in one tier."],
    );
}

#[test]
fn an_id_that_is_no_outcome_in_a_tier_is_refused() {
    let run = edited("rank_unknown", "check", &[("    4  O-4\n", "    4  O-4 O-99\n")]);
    assert_faults(&run, &["No Outcome is called `O-99`."]);
    // only the bad id is marked: it starts at column 12 of line 66 and is 4 characters long
    assert!(run.err.contains("  data.veral:66:12\n"), "{}", run.err);
    assert!(
        run.err.contains(&format!("|{}^^^^\n", " ".repeat(12))),
        "{}",
        run.err
    );
}

#[test]
fn tier_numbers_are_unique_positive_whole_numbers_in_increasing_order() {
    let run = edited("rank_dup_tier", "check", &[("    4  O-4\n", "    2  O-4\n")]);
    assert_faults(
        &run,
        &["Tier 2 is written twice in `rank Outcome`; put its ids on one line."],
    );
    let run = edited(
        "rank_order",
        "check",
        &[("    1  O-1\n    2  O-2 O-3\n", "    2  O-2 O-3\n    1  O-1\n")],
    );
    assert_faults(
        &run,
        &["Tier 1 comes after tier 2; write the tiers in increasing order."],
    );
    assert!(
        run.err
            .contains("Tier numbers may skip (1, 3, 7 is fine); they must only increase."),
        "{}",
        run.err
    );
    for bad in ["0", "x", "-1", "1.5", "+1"] {
        let run = edited(
            "rank_bad_number",
            "check",
            &[("    4  O-4\n", &format!("    {bad}  O-4\n"))],
        );
        let sentence = format!("`{bad}` is not a tier number.");
        assert!(run.err.contains(&sentence), "want `{sentence}` in:\n{}", run.err);
        assert_eq!(run.code, 1);
    }
}

#[test]
fn a_second_rank_block_for_the_class_is_refused_in_any_file() {
    let dir = folder(
        "rank_two_blocks",
        &[
            ("schema.veral", &shipped_schema()),
            ("people.veral", &read("people.veral")),
            ("data.veral", &read("valid.veral")),
            ("more.veral", "rank Outcome\n    9  O-5\n"),
        ],
    );
    let run = run_in(
        &dir,
        &[
            "check",
            "schema.veral",
            "people.veral",
            "data.veral",
            "more.veral",
        ],
    );
    assert_eq!(run.code, 1, "{}", run.err);
    assert!(
        run.err.contains("There is more than one `rank Outcome` block; the first is at line 63 of data.veral. Keep one block."),
        "{}",
        run.err
    );
    assert!(
        run.err.contains("more.veral:1:1"),
        "the second block is marked: {}",
        run.err
    );
}

#[test]
fn a_rank_block_for_a_class_with_no_rank_declaration_is_refused() {
    let run = edited(
        "rank_undeclared",
        "check",
        &[(RANK_BLOCK, &format!("{RANK_BLOCK}\nrank Term\n    1  term-a\n"))],
    );
    assert_faults(&run, &["No rank is declared for `Term` in the schema."]);
    assert!(
        run.err.contains("Ranks are declared for: Outcome."),
        "{}",
        run.err
    );
    assert!(
        run.err.contains(
            "Declare one with a line such as `rank Term by <field>: allow <values>`, or remove this block."
        ),
        "{}",
        run.err
    );
}

#[test]
fn a_rank_block_is_not_an_item_and_a_class_named_rank_is_an_item() {
    let schema = "class rank\n    id  identifier\n";
    let run = on_texts("rank_class", "check", schema, "rank r1\n");
    assert_eq!(run.code, 0, "{}", run.err);
    assert!(
        run.out.starts_with("structure ok: 1 item in 1 file (1 rank)\n"),
        "{}",
        run.out
    );
}

#[test]
fn each_static_check_of_a_rank_declaration_has_its_message() {
    let base = "enum St: a | b | c\nclass Out\n    id    identifier\n    st    St\n    note  text\nrank Out by st: allow a b, require a\n";
    let locs = ["6:6", "6:13", "6:13", "6:13", "6:25", "6:36", "6:34"];
    for (case, (from, to, sentence)) in [
        ("rank Out by st", "rank Nope by st", "No class is called `Nope`."),
        (
            "rank Out by st",
            "rank Out by zz",
            "The class Out has no field called `zz`.",
        ),
        (
            "rank Out by st",
            "rank Out by note",
            "The field `note` of Out is not an enum, so a rank cannot go by it.",
        ),
        (
            "    st    St\n",
            "    st?   St\n",
            "The field `st` of Out is not a single required value, so a rank cannot go by it.",
        ),
        ("allow a b", "allow a x", "`x` is not a value of St."),
        ("require a", "require x", "`x` is not a value of St."),
        (
            "allow a b, require a",
            "allow a, require b",
            "`b` is in `require` but not in `allow`.",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let run = on_texts(
            "rank_static",
            "check",
            &base.replace(from, to),
            "Out o1\n    st    a\n    note  x\n",
        );
        assert_eq!(run.code, 1, "{from} -> {to}: {}", run.err);
        assert!(
            run.err.contains(sentence),
            "{from} -> {to}: want `{sentence}` in:\n{}",
            run.err
        );
        let at = format!("schema.veral:{}\n", locs[case]);
        assert!(
            run.err.contains(&at),
            "{from} -> {to}: want `{at}` in:\n{}",
            run.err
        );
    }
    let twice = format!("{base}rank Out by st: allow a\n");
    let run = on_texts(
        "rank_twice_decl",
        "check",
        &twice,
        "Out o1\n    st    a\n    note  x\n",
    );
    assert!(
        run.err.contains("The class Out already has a rank (line 6)."),
        "{}",
        run.err
    );
    assert!(run.err.contains("schema.veral:7:6\n"), "{}", run.err);
}

#[test]
fn the_rank_and_summary_lines_have_their_syntax_faults() {
    for (text, sentence) in [
        ("summary Out\n", "A summary line needs a class, `by` and a field."),
        (
            "summary Out by st extra\n",
            "A summary line needs a class, `by` and a field.",
        ),
        (
            "rank Out by st extra: allow a\n",
            "A rank line needs a class, `by` and a field before the colon.",
        ),
        (
            "rank Out for st: allow a\n",
            "`for` is not what a rank line has here.",
        ),
        (
            "rank Out by st: , require a\n",
            "A rank line needs at least one value after `allow`.",
        ),
        (
            "summary Out for st\n",
            "`for` is not what a summary line has here.",
        ),
        (
            "rank Out by st allow a\n",
            "A rank line needs a class, `by` and a field, a colon and `allow` values.",
        ),
        ("rank Out by st: a b\n", "`a` is not what a rank line has here."),
        (
            "rank Out by st: allow\n",
            "A rank line needs at least one value after `allow`.",
        ),
        (
            "rank Out by st: allow a, need b\n",
            "`need` is not what a rank line has here.",
        ),
        (
            "rank Out by st: allow a, require\n",
            "A rank line needs at least one value after `require`.",
        ),
        (
            "rank Out by st: allow a, require a, require b\n",
            "A rank line has `allow` and, after one comma, `require`.",
        ),
        (
            "rank Out by st: allow a!\n",
            "`a!` is not a value an enum can hold.",
        ),
    ] {
        let error = parse_schema("s.veral", text).expect_err(text);
        assert!(
            error.to_string().contains(sentence),
            "{text}: want `{sentence}` in:\n{error}"
        );
    }
}

// ---- the derived priority in `veral show` ----

#[test]
fn show_prints_the_derived_priority_best_adopted_tier_else_provisional_else_unranked() {
    let run = edited("show_tiers", "show", &[]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(
        run.out,
        "R-1 (approved, tier 1): The placeholder system shall Placeholder response A.\n\
         R-2 (draft, tier 2, provisional): The placeholder system shall Placeholder response B.\n"
    );
    // R-2 serves only an unwritten outcome and a retired one: nothing ranked
    let run = edited(
        "show_unranked",
        "show",
        &[
            (
                "    serves     O-3\n    serves     O-4\n",
                "    serves     O-5\n    serves     O-6\n",
            ),
            ("    2  O-2 O-3\n    4  O-4\n", "    2  O-2\n"),
        ],
    );
    assert_eq!(run.code, 0, "{}", run.err);
    assert!(run.out.contains("R-2 (draft, unranked): "), "{}", run.out);
}

#[test]
fn an_adopted_outcome_beats_a_better_ranked_one_that_is_not_adopted() {
    // R-2 serves O-3 (proposed, tier 2) and O-2 is adopted in tier 5: adopted wins, so the tier is 5, not provisional
    let run = edited(
        "show_adopted_wins",
        "show",
        &[
            (
                "    serves     O-3\n    serves     O-4\n",
                "    serves     O-3\n    serves     O-2\n",
            ),
            (
                "    2  O-2 O-3\n    4  O-4\n",
                "    2  O-3\n    4  O-4\n    5  O-2\n",
            ),
        ],
    );
    assert_eq!(run.code, 0, "{}", run.err);
    assert!(run.out.contains("R-2 (draft, tier 5): "), "{}", run.out);
}

#[test]
fn show_of_a_schema_with_no_rank_prints_no_priority() {
    let schema =
        std::fs::read_to_string(format!("{FIXTURES}/../schema.veral")).expect("the requirements schema");
    let dir = folder("show_no_rank", &[("schema.veral", &schema)]);
    let run = run_in(
        &dir,
        &["show", "schema.veral", &format!("{FIXTURES}/../ears/valid.veral")],
    );
    assert_eq!(run.code, 0, "{}", run.err);
    assert!(
        !run.out.contains("tier") && !run.out.contains("unranked"),
        "{}",
        run.out
    );
}

#[test]
fn a_target_that_the_parser_stopped_inside_is_not_gated_for_a_line_it_never_read() {
    let run = on_texts(
        "gate_cut",
        "check",
        ORDERS,
        "Order o-1\n    phase  done\n    covers i-1\nItem i-1\n    state\n",
    );
    assert_eq!(run.code, 1, "{}", run.err);
    assert!(run.err.contains("The field `state` has no value."), "{}", run.err);
    assert!(!run.err.contains("must be ok"), "{}", run.err);
    assert!(run.err.ends_with("1 problem in 1 file.\n"), "{}", run.err);
}

#[test]
fn show_reads_the_adopted_value_from_the_require_list_of_the_rank() {
    let schema = "enum St: draft | live\nclass Term\n    id    identifier\n    word  text\nclass Goal\n    id     identifier\n    state  St\n\
                  class Requirement\n    id          identifier\n    system      Term\n    obligation  text\n    response    text\n    status      text\n    serves+     Goal\n\
                  class Scenario\n    id         identifier\n    verifies+  Requirement\nrank Goal by state: allow live draft, require live\n";
    let data = "Term t1\n    word  w\nGoal g1\n    state  live\nGoal g2\n    state  draft\n\
                Requirement R1\n    system  t1\n    obligation  shall\n    response  x.\n    status  ok\n    serves  g1\n\
                Requirement R2\n    system  t1\n    obligation  shall\n    response  x.\n    status  ok\n    serves  g2\nrank Goal\n    1  g1\n    2  g2\n";
    let run = on_texts("show_require", "show", schema, data);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(
        run.out,
        "R1 (ok, tier 1): The w shall x.\nR2 (ok, tier 2, provisional): The w shall x.\n"
    );
}

#[test]
fn an_outcome_that_must_be_ranked_is_asked_once_when_its_id_is_written_twice() {
    let o7 = "Outcome O-7\n    why        SAMPLE: a stated outcome F\n    standing   adopted\n    written_by human\n    adopted_by p-a\n\n";
    let run = edited(
        "rank_dup_instance",
        "check",
        &[
            ("Requirement R-1\n", &format!("{o7}{o7}Requirement R-1\n")),
            (
                "    serves     O-2\n\nRequirement R-2",
                "    serves     O-2\n    serves     O-7\n\nRequirement R-2",
            ),
        ],
    );
    assert_faults(
        &run,
        &[
            "`O-7` is already the id of a Outcome",
            "O-7 is adopted but sits in no tier of `rank Outcome`; add it to a tier line.",
        ],
    );
    assert_eq!(run.err.matches("sits in no tier").count(), 1, "{}", run.err);
}

#[test]
fn an_empty_tier_line_is_a_fault() {
    let run = edited("rank_empty_tier", "check", &[("    4  O-4\n", "    4\n")]);
    assert_eq!(run.code, 1, "{}", run.err);
    assert!(run.err.contains("The field `4` has no value."), "{}", run.err);
}

#[test]
fn a_second_summary_of_a_class_is_refused() {
    let schema =
        "enum St: a | b\nclass Out\n    id  identifier\n    st  St\nsummary Out by st\nsummary Out by st\n";
    let run = on_texts("summary_twice", "check", schema, "Out o1\n    st  a\n");
    assert_eq!(run.code, 1, "{}", run.err);
    assert!(
        run.err.contains("The class Out already has a summary (line 5)."),
        "{}",
        run.err
    );
    assert!(run.err.contains("schema.veral:6:9"), "{}", run.err);
}

#[test]
fn the_tails_of_the_gate_and_of_the_or_part_are_checked_word_by_word() {
    for (text, sentence) in [
        (
            "rule T: if f = a then every g has h v\n",
            "`v` is not what a rule has here.",
        ),
        (
            "rule T: if f = a then every g has h =\n",
            "The rule ends too soon.",
        ),
        (
            "rule T: if f = a then referenced by B.g or h nope empty\n",
            "`nope` is not what a rule has here.",
        ),
        (
            "rule T: if f = a then referenced by B.g or\n",
            "The rule ends too soon.",
        ),
        (
            "rule T: if f = a then h not nope\n",
            "`nope` is not what a rule has here.",
        ),
    ] {
        let error = parse_schema("t.veral", text).expect_err(text);
        assert!(
            error.to_string().contains(sentence),
            "{text}: want `{sentence}` in:\n{error}"
        );
    }
}

#[test]
fn every_why_and_evidence_in_the_fixtures_and_examples_is_a_sample_or_a_placeholder() {
    let mut found = 0;
    for dir in [FIXTURES, EXAMPLES] {
        for entry in std::fs::read_dir(dir).expect("the folder reads") {
            let path = entry.expect("an entry").path();
            let is_data = path.extension().is_some_and(|extension| extension == "veral")
                && path.file_name().is_some_and(|name| name != "schema.veral");
            if !is_data {
                continue;
            }
            let text = std::fs::read_to_string(&path).expect("the file reads");
            for line in text.lines() {
                for field in ["why", "evidence"] {
                    let Some(value) = line.strip_prefix(&format!("    {field} ")) else {
                        continue;
                    };
                    found += 1;
                    let value = value.trim_start();
                    assert!(
                        value.starts_with("SAMPLE:") || value.starts_with("TODO(someone)"),
                        "{}: a `{field}` that is not a SAMPLE or a TODO(someone) placeholder: {line}",
                        path.display()
                    );
                }
            }
        }
    }
    assert!(found >= 10, "the test found only {found} lines");
}

// ---- the worked example ----

#[test]
fn the_worked_example_passes_with_its_people_and_outcomes_and_show_prints_the_tiers() {
    let schema = "schema.veral".to_string();
    let files = ["people.veral", "outcomes.veral", "password-reset.veral"];
    let mut args = vec!["check", schema.as_str()];
    args.extend(files);
    let run = run_in(Path::new(EXAMPLES), &args);
    assert_eq!(run.code, 0, "{}", run.err);
    assert!(run.out.starts_with("structure ok: "), "{}", run.out);
    assert!(
        run.out.contains("\nOutcome by standing: 1 proposed, 1 adopted\n"),
        "{}",
        run.out
    );
    let mut args = vec!["show", schema.as_str()];
    args.extend(files);
    let run = run_in(Path::new(EXAMPLES), &args);
    assert_eq!(run.code, 0, "{}", run.err);
    let want =
        std::fs::read_to_string(format!("{EXAMPLES}/password-reset.show.txt")).expect("the expected output");
    assert_eq!(run.out, want);
}
