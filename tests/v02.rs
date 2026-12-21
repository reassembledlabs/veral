//! What Veral v0.2 adds: whole-line comments (SPEC.md 2.2), the pass message (README, `check`), the slot table
//! (`slots ... by ...`, SPEC.md 3.1 and 6), the referenced-by rule (SPEC.md 3.1 and 6) and the `show` command. The shipped
//! requirements schema is exercised in `ears.rs`; this file uses small schemas of its own, written to a temporary folder, so that
//! each rule is tried on two class pairs and each static check on its own text.
use std::path::{Path, PathBuf};
use std::process::Command;
use veral_core::model::{SlotSpecModel, parse_data, parse_schema};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/veral-core/tests/fixtures");

/// What one run of the program gave.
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

/// A folder of its own for one test, under the target's temporary folder, with the given files written in it.
fn folder(test: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("veral-v02")
        .join(test);
    std::fs::create_dir_all(&dir).expect("the temporary folder is made");
    for (name, text) in files {
        std::fs::write(dir.join(name), text).expect("a file is written");
    }
    dir
}

/// `veral <verb> schema.veral data.veral` on these two texts.
fn on_texts(test: &str, verb: &str, schema: &str, data: &str) -> Run {
    let dir = folder(test, &[("schema.veral", schema), ("data.veral", data)]);
    run_in(&dir, &[verb, "schema.veral", "data.veral"])
}

fn on_fixtures(args: &[&str]) -> Run {
    run_in(Path::new(FIXTURES), args)
}

fn read(name: &str) -> String {
    std::fs::read_to_string(format!("{FIXTURES}/{name}"))
        .unwrap_or_else(|error| panic!("cannot read {name}: {error}"))
}

fn marks(width: usize, col: usize, len: usize) -> String {
    format!(
        "  {} | {}{}",
        " ".repeat(width),
        " ".repeat(col - 1),
        "^".repeat(len)
    )
}

const NOT_CHECKED: &str = "not checked:  requirements agreeing with each other; slot text matching the glossary; scenarios fitting their requirement; meaning per pattern\n";

// ---- comments (SPEC.md 2.2, 2.3) ----

#[test]
fn a_whole_line_comment_at_depth_0_or_4_is_ignored() {
    let text = "# a comment\nItem i1\n# at depth 0, inside a block\n    # at depth 4\n    p  one\n    # between two field lines\n    q  two\n\
                Item i2\n    p  one\n    # between a field line and its continuation\n        more\n";
    let model = parse_data("c.veral", text).expect("the data reads");
    assert_eq!(model.blocks.len(), 2);
    let names: Vec<&str> = model.blocks[0].fields.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["p", "q"]);
    assert_eq!(
        model.blocks[1].fields[0].value, "one more",
        "the comment does not split the value"
    );
    let schema = "# note\nenum E: a | b\nclass C\n    # about id\n    id  identifier\n# end\n";
    let model = parse_schema("s.veral", schema).expect("the schema reads");
    assert_eq!((model.enums.len(), model.classes[0].fields.len()), (1, 1));
}

#[test]
fn a_hash_inside_a_value_or_at_depth_8_stays_text() {
    let text = "Item i1\n    p  a # b\n    q  #hash\n        # eight\n    r\n        # eight only\n";
    let model = parse_data("c.veral", text).expect("the data reads");
    let values: Vec<&str> = model.blocks[0].fields.iter().map(|f| f.value.as_str()).collect();
    assert_eq!(values, ["a # b", "#hash # eight", "# eight only"]);
}

#[test]
fn a_comment_keeps_the_line_numbers_of_the_lines_after_it() {
    let error =
        parse_data("c.veral", "# one\n# two\nItem i1 extra\n").expect_err("a second word on the header");
    assert_eq!(error.faults()[0].line, 3);
    let error =
        parse_data("c.veral", "  # two spaces\n").expect_err("an indent of 2 is still an indent fault");
    assert!(error.to_string().contains("The indent is 2 spaces"), "{error}");
}

// ---- the pass message (README, `check`) ----

const SLOTS: &str = "enum Kind: a | b | c\nclass Item\n    id      identifier\n    kind    Kind\n    p?      text\n    q?      text\n    r?      text\n\
                     slots Item by kind: p | q | r\n    a   none\n    b   p\n    c   at least 2\n";
const SLOTS_DATA: &str =
    "Item i1\n    kind  a\nItem i2\n    kind  b\n    p  x\nItem i3\n    kind  c\n    p  x\n    q  y\n";

#[test]
fn the_pass_message_says_what_was_checked_and_what_was_not() {
    let run = on_texts("pass_slots", "check", SLOTS, SLOTS_DATA);
    assert_eq!(run.code, 0, "{}", run.err);
    let want = format!(
        "structure ok: 3 items in 1 file (3 Item)\nchecked:      well-formed; 1 slot table\n{NOT_CHECKED}"
    );
    assert_eq!(run.out, want);
    assert_eq!(run.err, "");
    assert!(!run.out.contains("compiles"));
}

#[test]
fn the_checked_list_names_only_what_the_schema_ran() {
    let schema = "class Goal\n    id  identifier /G-[0-9]+/\n    to? Goal\nrule Goal: if id = x then to not empty\nrule Goal: if id = y then to empty\n";
    let run = on_texts(
        "pass_rules",
        "check",
        schema,
        "Goal G-1\n    to  G-1\nGoal G-2\n    to  G-1\n",
    );
    assert_eq!(run.code, 0, "{}", run.err);
    let want = format!(
        "structure ok: 2 items in 1 file (2 Goal)\nchecked:      well-formed; references resolve; ids match their patterns; 2 if-then rules\n{NOT_CHECKED}"
    );
    assert_eq!(run.out, want);
    let one = "class Goal\n    id  identifier\nrule Goal: if id = x then id empty\n";
    let run = on_texts("pass_one_rule", "check", one, "Goal G-1\n");
    assert!(
        run.out.contains("checked:      well-formed; 1 if-then rule\n"),
        "{}",
        run.out
    );
}

// ---- the slot table ----

#[test]
fn a_slot_table_reads_into_its_model() {
    let model = parse_schema("s.veral", SLOTS).expect("the schema reads");
    let table = &model.slot_tables[0];
    assert_eq!((table.class.as_str(), table.by_field.as_str()), ("Item", "kind"));
    assert_eq!(table.group, ["p", "q", "r"]);
    let specs: Vec<(&str, &SlotSpecModel)> =
        table.lines.iter().map(|l| (l.value.as_str(), &l.spec)).collect();
    assert_eq!(
        specs,
        [
            ("a", &SlotSpecModel::None),
            ("b", &SlotSpecModel::Only(vec!["p".to_string()])),
            ("c", &SlotSpecModel::AtLeast(2)),
        ]
    );
}

#[test]
fn a_slot_name_cannot_be_none_or_at_and_at_least_needs_a_number() {
    for (text, want) in [
        ("slots Item by kind: p | none\n", "`none` cannot be a slot name"),
        ("slots Item by kind: at | p\n", "`at` cannot be a slot name"),
        (
            "slots Item by kind: p\n    a  at least\n",
            "`at least` is written `at least <n>`",
        ),
        (
            "slots Item by kind: p\n    a  at least x\n",
            "`at least` is written `at least <n>`",
        ),
        (
            "slots Item by kind: p\n    a  at least +2\n",
            "`at least` is written `at least <n>`",
        ),
        (
            "slots Item by kind: p\n    a  none p\n",
            "`none` stands alone on a slot line",
        ),
    ] {
        let error = parse_schema("s.veral", text).expect_err(text);
        assert!(error.to_string().contains(want), "{text}: {error}");
    }
}

#[test]
fn a_slot_table_forbids_the_slots_a_line_does_not_list() {
    let run = on_texts(
        "slot_forbidden",
        "check",
        SLOTS,
        "Item i1\n    kind  a\n    p  x\n",
    );
    let want = [
        "error: rule-failed".to_string(),
        "  data.veral:2:5".to_string(),
        "  Item i1 has kind a, which uses no slot, so it must have no `p` line.".to_string(),
        String::new(),
        "  2 |     kind  a".to_string(),
        marks(1, 5, 7),
        "  3 |     p  x".to_string(),
        marks(1, 5, 4),
        String::new(),
        "  The slot line (schema line 9):".to_string(),
        "      a   none".to_string(),
        "  Remove the `p` line, or set `kind` to one of: b, c.".to_string(),
        String::new(),
        "1 problem in 1 file.".to_string(),
        String::new(),
    ]
    .join("\n");
    assert_eq!(run.code, 1);
    assert_eq!(run.err, want);
    assert_eq!(run.out, "");
}

#[test]
fn a_slot_table_names_the_slots_a_line_uses_when_it_forbids_another() {
    let run = on_texts(
        "slot_forbidden_named",
        "check",
        SLOTS,
        "Item i1\n    kind  b\n    p  x\n    q  y\n",
    );
    assert_eq!(run.code, 1);
    assert!(
        run.err
            .contains("Item i1 has kind b, which uses `p` only, so it must have no `q` line."),
        "{}",
        run.err
    );
    assert_eq!(run.err.matches("error: ").count(), 1, "{}", run.err);
}

#[test]
fn a_slot_table_needs_the_slots_a_line_lists() {
    let run = on_texts("slot_needed", "check", SLOTS, "Item i1\n    kind  b\n");
    assert_eq!(run.code, 1);
    assert!(
        run.err.contains("Item i1 has kind b, which needs a `p` line."),
        "{}",
        run.err
    );
    assert!(
        run.err
            .contains("  Add a `p` line, or set `kind` to one of: a, c.\n"),
        "{}",
        run.err
    );
    assert_eq!(run.err.matches("error: ").count(), 1, "{}", run.err);
}

#[test]
fn at_least_k_counts_the_slots_that_have_a_line() {
    let run = on_texts(
        "slot_at_least",
        "check",
        SLOTS,
        "Item i1\n    kind  c\n    p  x\nItem i2\n    kind  c\n",
    );
    assert_eq!(run.code, 1);
    assert!(
        run.err
            .contains("Item i1 has kind c, which needs at least 2 of `p`, `q`, `r`; it has 1."),
        "{}",
        run.err
    );
    assert!(
        run.err
            .contains("Item i2 has kind c, which needs at least 2 of `p`, `q`, `r`; it has 0."),
        "{}",
        run.err
    );
    assert!(
        run.err
            .contains("  Add a `q` or `r` line, or set `kind` to one of: a, b.\n"),
        "{}",
        run.err
    );
    assert!(run.err.ends_with("2 problems in 1 file.\n"), "{}", run.err);
    // no slot is forbidden by `at least`: three slots are fine
    let run = on_texts(
        "slot_at_least_three",
        "check",
        SLOTS,
        "Item i1\n    kind  c\n    p  x\n    q  y\n    r  z\n",
    );
    assert_eq!(run.code, 0, "{}", run.err);
}

/// A slot table that is changed in one place, with the first fragment of its message.
fn schema_with(from: &str, to: &str) -> String {
    assert!(SLOTS.contains(from), "`{from}` is in the test schema");
    SLOTS.replace(from, to)
}

#[test]
fn each_static_check_of_a_slot_table_has_its_message() {
    let cases: Vec<(String, &str, &str)> = vec![
        (
            schema_with("slots Item", "slots Nope"),
            "unknown-class",
            "No class is called `Nope`.",
        ),
        (
            schema_with("by kind", "by zz"),
            "unknown-field",
            "The class Item has no field called `zz`.",
        ),
        (
            schema_with("by kind", "by p"),
            "syntax",
            "The field `p` of Item is not an enum, so a slot table cannot go by it.",
        ),
        (
            schema_with("p | q | r", "p | q | zz"),
            "unknown-field",
            "The class Item has no field called `zz`.",
        ),
        (
            schema_with("    r?      text\n", "    r       text\n"),
            "syntax",
            "The slot `r` of Item is not optional; mark it `?` in the class.",
        ),
        (
            schema_with("p | q | r", "p | q | q"),
            "syntax",
            "`q` is listed twice in the slot group.",
        ),
        (
            schema_with("    c   at least 2\n", ""),
            "missing-field",
            "The slot table for Item by kind has no line for `c`.",
        ),
        (
            schema_with("    c   at least 2\n", "    c   at least 2\n    c   none\n"),
            "repeated-field",
            "The slot table for Item by kind has two lines for `c`.",
        ),
        (
            schema_with("    b   p\n", "    b   kind\n"),
            "unknown-field",
            "`kind` is not a slot of this table.",
        ),
        (
            schema_with("    c   at least 2\n", "    c   at least 0\n"),
            "syntax",
            "`at least 0` is out of range; the table has 3 slots, so the number is 1 to 3.",
        ),
        (
            schema_with("    c   at least 2\n", "    c   at least 4\n"),
            "syntax",
            "`at least 4` is out of range; the table has 3 slots, so the number is 1 to 3.",
        ),
        (
            schema_with("    b   p\n", "    z   p\n    b   p\n"),
            "unknown-value",
            "`z` is not a value of Kind.",
        ),
    ];
    for (index, (schema, check, sentence)) in cases.iter().enumerate() {
        let run = on_texts(&format!("slot_static_{index}"), "check", schema, SLOTS_DATA);
        assert_eq!(run.code, 1, "case {index} ({sentence}) must fail: {}", run.out);
        assert!(
            run.err.starts_with(&format!("error: {check}\n")),
            "case {index}:\n{}",
            run.err
        );
        assert!(
            run.err.contains(sentence),
            "case {index}: want `{sentence}` in:\n{}",
            run.err
        );
        assert!(
            run.err.ends_with("1 problem in 1 file.\n"),
            "case {index}:\n{}",
            run.err
        );
    }
}

// ---- the referenced-by rule ----

const GOALS: &str = "enum Stage: open | done\nclass Goal\n    id       identifier /G-[0-9]+/\n    stage    Stage\n    reason?  text\n\
                     class Task\n    id       identifier /T-[0-9]+/\n    serves*  Goal\n    note?    text\n\
                     rule Goal: if stage = done then referenced by Task.serves or reason not empty\n";

#[test]
fn a_referenced_rule_reads_into_its_model() {
    let model = parse_schema("s.veral", GOALS).expect("the schema reads");
    let rule = &model.referenced_rules[0];
    let fields = (
        &rule.class,
        &rule.when_field,
        &rule.value,
        &rule.other_class,
        &rule.other_field,
        &rule.escape_field,
    );
    assert_eq!(
        fields,
        (
            &"Goal".to_string(),
            &"stage".to_string(),
            &"done".to_string(),
            &"Task".to_string(),
            &"serves".to_string(),
            &Some("reason".to_string())
        )
    );
    assert!(
        model.rules.is_empty(),
        "the referenced-by form is not a plain rule"
    );
}

#[test]
fn a_goal_that_is_done_needs_a_task_that_serves_it_or_a_reason() {
    let ok = "Goal G-1\n    stage  done\nTask T-1\n    serves  G-1\nGoal G-2\n    stage  done\n    reason  Placeholder reason.\nGoal G-3\n    stage  open\n";
    let run = on_texts("goals_ok", "check", GOALS, ok);
    assert_eq!(run.code, 0, "{}", run.err);
    assert!(run.out.contains("1 referenced-by rule\n"), "{}", run.out);
    let bad = "Goal G-1\n    stage  done\nGoal G-2\n    stage  done\nTask T-1\n    serves  G-2\n";
    let run = on_texts("goals_bad", "check", GOALS, bad);
    let want = [
        "error: rule-failed".to_string(),
        "  data.veral:2:5".to_string(),
        "  Goal G-1 is done, so some Task must refer to it in `serves`, or it needs a `reason` line."
            .to_string(),
        String::new(),
        "  2 |     stage  done".to_string(),
        marks(1, 5, 11),
        String::new(),
        "  The rule (schema line 10):".to_string(),
        "      if stage = done then referenced by Task.serves or reason not empty".to_string(),
        "  Add a `reason` line, or a Task with a `serves` line for G-1, or set `stage` to `open`."
            .to_string(),
        String::new(),
        "1 problem in 1 file.".to_string(),
        String::new(),
    ]
    .join("\n");
    assert_eq!(run.code, 1);
    assert_eq!(run.err, want);
}

#[test]
fn each_static_check_of_a_referenced_rule_has_its_message() {
    let rule = "rule Goal: if stage = done then referenced by Task.serves or reason not empty";
    let cases: [(&str, &str, &str); 7] = [
        (
            "rule Nope: if stage = done then referenced by Task.serves or reason not empty",
            "unknown-class",
            "No class is called `Nope`.",
        ),
        (
            "rule Goal: if stage = done then referenced by Nope.serves or reason not empty",
            "unknown-class",
            "No class is called `Nope`.",
        ),
        (
            "rule Goal: if stage = done then referenced by Task.zz or reason not empty",
            "unknown-field",
            "The class Task has no field called `zz`.",
        ),
        (
            "rule Goal: if stage = done then referenced by Task.note or reason not empty",
            "unknown-field",
            "The field `note` of Task is not a reference to Goal.",
        ),
        (
            "rule Goal: if stage = done then referenced by Goal.reason or reason not empty",
            "unknown-field",
            "The field `reason` of Goal is not a reference to Goal.",
        ),
        (
            "rule Goal: if stage = done then referenced by Task.serves or zz not empty",
            "unknown-field",
            "The class Goal has no field called `zz`.",
        ),
        (
            "rule Goal: if stage = late then referenced by Task.serves or reason not empty",
            "unknown-value",
            "`late` is not a value of Stage.",
        ),
    ];
    for (index, (changed, check, sentence)) in cases.iter().enumerate() {
        let schema = GOALS.replace(rule, changed);
        let run = on_texts(
            &format!("goals_static_{index}"),
            "check",
            &schema,
            "Goal G-1\n    stage  open\n",
        );
        assert_eq!(run.code, 1, "case {index} must fail: {}", run.out);
        assert!(
            run.err.starts_with(&format!("error: {check}\n")),
            "case {index}:\n{}",
            run.err
        );
        assert!(
            run.err.contains(sentence),
            "case {index}: want `{sentence}` in:\n{}",
            run.err
        );
        assert!(
            run.err.ends_with("1 problem in 1 file.\n"),
            "case {index}:\n{}",
            run.err
        );
    }
}

#[test]
fn a_referenced_rule_is_read_by_position_so_its_words_may_name_fields() {
    let text = "class T\n    id  identifier\n    referenced?  text\n    by*  T\n    or?  text\n\
                rule T: if referenced = by then referenced by T.by or or not empty\n\
                rule T: if referenced = a then referenced not empty\n";
    let model = parse_schema("s.veral", text).expect("the schema reads");
    assert_eq!(model.referenced_rules.len(), 1);
    assert_eq!(model.rules.len(), 1);
    assert_eq!(model.rules[0].then_field, "referenced");
    for (rule, want) in [
        (
            "rule T: if x = a then referenced by T.by or y not empty extra\n",
            "Nothing may follow `not empty`.",
        ),
        (
            "rule T: if x = a then referenced by T or y not empty\n",
            "`T` is not a class and a field, as in `Scenario.verifies`.",
        ),
        (
            "rule T: if x = a then referenced by T.by and y not empty\n",
            "`and` is not what a rule has here.",
        ),
        (
            "rule T: if x = a then referenced by T.by or y\n",
            "The rule ends too soon.",
        ),
    ] {
        let error = parse_schema("s.veral", rule).expect_err(rule);
        assert!(error.to_string().contains(want), "{rule}: {error}");
    }
}

#[test]
fn a_plain_rule_that_wants_a_field_to_have_a_line_says_so() {
    let schema =
        "class T\n    id  identifier\n    a?  text\n    b?  text\nrule T: if a = x then b not empty\n";
    let run = on_texts("plain_rule", "check", schema, "T t1\n    a  x\n");
    assert_eq!(run.code, 1);
    assert!(
        run.err
            .contains("T t1 breaks a rule: its a is x but it has no b."),
        "{}",
        run.err
    );
    assert!(
        run.err.contains("  Add a `b` line, or change `a`.\n"),
        "{}",
        run.err
    );
}

#[test]
fn a_rule_that_wants_a_field_empty_says_so_and_asks_for_the_line_to_go() {
    // the message of `then <field> empty`: the condition line is the primary place, the first line of the field is marked as well
    let schema = "class T\n    id  identifier\n    a?  text\n    b?  text\nrule T: if a = x then b empty\n";
    let run = on_texts("plain_empty_rule", "check", schema, "T t1\n    a  x\n    b  y\n");
    let want = [
        "error: rule-failed".to_string(),
        "  data.veral:2:5".to_string(),
        "  T t1 breaks a rule: its a is x, so it must have no `b` line.".to_string(),
        String::new(),
        "  2 |     a  x".to_string(),
        marks(1, 5, 4),
        "  3 |     b  y".to_string(),
        marks(1, 5, 4),
        String::new(),
        "  The rule (schema line 5):".to_string(),
        "      if a = x then b empty".to_string(),
        "  Remove the `b` line, or change `a`.".to_string(),
        String::new(),
        "1 problem in 1 file.".to_string(),
        String::new(),
    ]
    .join("\n");
    assert_eq!(run.code, 1);
    assert_eq!(run.err, want);
}

// ---- show ----

#[test]
fn show_prints_each_requirement_as_one_ears_sentence_in_file_order() {
    let run = on_fixtures(&["show", "schema.veral", "ears/valid.veral"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(run.out, read("ears/valid.show.txt"));
    assert_eq!(run.err, "");
}

#[test]
fn show_puts_the_clauses_in_ears_order_and_files_in_the_order_given() {
    let dir = folder(
        "show_order",
        &[
            (
                "a.veral",
                "Requirement R-2\n    pattern  event\n    system  t\n    obligation  may\n    when  second file\n    response  do b.\n    status  draft\n    uses  t\n",
            ),
            (
                "b.veral",
                "Term t\n    word  the thing\n    kind  thing\n    meaning  m\n\
                        Requirement R-1\n    pattern  complex\n    system  t\n    obligation  should\n    if  c\n    when  e\n    where  w\n    while  s\n    response  do a.\n    status  draft\n    uses  t\n",
            ),
        ],
    );
    let schema = std::fs::read_to_string(format!("{FIXTURES}/schema.veral")).expect("the schema");
    std::fs::write(dir.join("schema.veral"), schema).expect("a copy of the schema");
    let run = run_in(&dir, &["show", "schema.veral", "a.veral", "b.veral"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(
        run.out,
        "R-2 (draft): When second file, the the thing may do b.\n\
         R-1 (draft): Where w, while s, when e, if c, then the the thing should do a.\n"
    );
}

#[test]
fn show_prints_nothing_when_the_check_fails_and_exits_like_check() {
    let run = on_fixtures(&[
        "show",
        "schema.veral",
        "ears/terms.veral",
        "ears/event-needs-when.veral",
    ]);
    assert_eq!(run.code, 1);
    assert_eq!(run.out, "");
    assert!(run.err.starts_with("error: rule-failed\n"), "{}", run.err);
    let run = on_fixtures(&["show", "schema.veral"]);
    assert_eq!(run.code, 2);
    assert!(
        run.err.starts_with("usage: veral check <schema> <data>..."),
        "{}",
        run.err
    );
    assert!(run.err.contains("veral show <schema> <data>..."), "{}", run.err);
}

#[test]
fn show_needs_a_schema_that_has_requirements() {
    let run = on_texts("show_shape", "show", SLOTS, SLOTS_DATA);
    assert_eq!(run.code, 2);
    assert_eq!(run.out, "");
    assert!(run.err.contains("veral show needs"), "{}", run.err);
    assert!(run.err.contains("class Requirement"), "{}", run.err);
}

#[test]
fn a_hash_inside_a_value_is_kept_by_show() {
    let run = on_fixtures(&["show", "schema.veral", "comments.veral"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(
        run.out,
        "R-1 (draft): When Placeholder # trigger, the placeholder system shall Placeholder response.\n"
    );
}

/// Static cases and syntax cases: each is one text and the fragment its
/// message holds, so a guard that is turned off turns one of them red.
#[test]
fn the_slot_table_needs_a_single_by_field_one_listing_of_each_slot_and_a_range_for_any_number() {
    let cases: Vec<(String, &str, &str)> = vec![
        (
            schema_with("    kind    Kind\n", "    kind?   Kind\n"),
            "syntax",
            "The field `kind` of Item is not a single required value, so a slot table cannot go by it.",
        ),
        (
            schema_with("    b   p\n", "    b   p p\n"),
            "syntax",
            "`p` is listed twice in the slot line.",
        ),
        (
            schema_with(
                "    c   at least 2\n",
                "    c   at least 99999999999999999999999\n",
            ),
            "syntax",
            "is out of range; the table has 3 slots, so the number is 1 to 3.",
        ),
    ];
    for (index, (schema, check, sentence)) in cases.iter().enumerate() {
        let run = on_texts(&format!("slot_review_{index}"), "check", schema, SLOTS_DATA);
        assert_eq!(run.code, 1, "case {index} must fail: {}", run.out);
        assert!(
            run.err.starts_with(&format!("error: {check}\n")),
            "case {index}:\n{}",
            run.err
        );
        assert!(
            run.err.contains(sentence),
            "case {index}: want `{sentence}`:\n{}",
            run.err
        );
        assert!(
            run.err.ends_with("1 problem in 1 file.\n"),
            "case {index}:\n{}",
            run.err
        );
    }
}

#[test]
fn the_slots_header_and_lines_have_their_syntax_faults() {
    for (text, want) in [
        ("slots Item by kind: p\n    a  p 1x\n", "`1x` is not a slot name."),
        (
            "slots Item by kind: p\n    a  p none\n",
            "`none` is not a slot name.",
        ),
        (
            "slots Item by kind: p\n    a  at least 2 3\n",
            "`at least` is written",
        ),
        ("slots Item by kind: p |\n", "A slot name is missing here."),
        (
            "slots Item by kind\n",
            "A slots line needs a class, `by` and a field, a colon and its slots.",
        ),
        (
            "slots Item by kind extra: p\n",
            "A slots line needs a class, `by` and a field before the colon.",
        ),
        (
            "slots Item at kind: p\n",
            "`at` is not what a slots line has here.",
        ),
        (
            "slots Item by kind: p\n    a  none\n        more\n",
            "A line of 8 spaces continues a value",
        ),
        (
            "slots Item by kind: p\n    a\n",
            "needs `none`, slots or `at least <n>`.",
        ),
    ] {
        let error = parse_schema("s.veral", text).expect_err(text);
        assert!(error.to_string().contains(want), "{text}: {error}");
    }
}

#[test]
fn a_referenced_rule_needs_its_condition_field() {
    let schema = GOALS.replace("if stage = done then", "if zz = done then");
    let run = on_texts(
        "goals_condition_field",
        "check",
        &schema,
        "Goal G-1\n    stage  open\n",
    );
    assert_eq!(run.code, 1);
    assert!(run.err.starts_with("error: unknown-field\n"), "{}", run.err);
    assert!(
        run.err.contains("The class Goal has no field called `zz`."),
        "{}",
        run.err
    );
    assert!(run.err.ends_with("1 problem in 1 file.\n"), "{}", run.err);
}

const GOALS_AND_NOTES: &str = "enum Stage: open | done\nclass Goal\n    id       identifier /G-[0-9]+/\n    stage    Stage\n    reason?  text\n\
                     class Task\n    id       identifier /T-[0-9]+/\n    serves*  Goal\n    also*    Goal\n\
                     class Note\n    id       identifier /N-[0-9]+/\n    serves*  Goal\n\
                     rule Goal: if stage = done then referenced by Task.serves or reason not empty\n";

#[test]
fn only_the_named_class_and_the_named_field_make_a_reference() {
    // a Note names the goal in a field called `serves`, and a Task names it in another field: neither is `Task.serves`
    let data = "Goal G-1\n    stage  done\nNote N-1\n    serves  G-1\nTask T-1\n    also  G-1\n";
    let run = on_texts("goals_named_only", "check", GOALS_AND_NOTES, data);
    assert_eq!(run.code, 1);
    assert_eq!(run.err.matches("error: ").count(), 1, "{}", run.err);
    assert!(
        run.err
            .contains("Goal G-1 is done, so some Task must refer to it in `serves`"),
        "{}",
        run.err
    );
    let run = on_texts(
        "goals_named_ok",
        "check",
        GOALS_AND_NOTES,
        &format!("{data}Task T-2\n    serves  G-1\n"),
    );
    assert_eq!(run.code, 0, "{}", run.err);
}

#[test]
fn a_block_the_parser_stopped_inside_is_not_checked_for_what_it_lacks() {
    // SPEC.md D0: a bad indent ends the lexer inside the block, so its missing fields and its rules are not judged
    let run = on_texts("d0_rule", "check", GOALS, "Goal G-1\n    stage  done\n  bad\n");
    assert_eq!(run.code, 1);
    assert_eq!(run.err.matches("error: ").count(), 1, "{}", run.err);
    assert!(run.err.starts_with("error: syntax\n"), "{}", run.err);
    let run = on_texts("d0_missing", "check", GOALS, "Goal G-1\n  bad\n");
    assert_eq!(run.err.matches("error: ").count(), 1, "{}", run.err);
    assert!(run.err.starts_with("error: syntax\n"), "{}", run.err);
}

#[test]
fn a_block_of_the_other_class_that_was_cut_short_still_counts_as_a_reference() {
    // SPEC.md 6.2: the Task is unfinished, but the line that names the goal was read, so the goal is referenced
    let data = "Goal G-1\n    stage  done\nTask T-1\n    serves  G-1\n  bad\n";
    let run = on_texts("d0_evidence", "check", GOALS, data);
    assert_eq!(run.code, 1);
    assert_eq!(run.err.matches("error: ").count(), 1, "{}", run.err);
    assert!(run.err.starts_with("error: syntax\n"), "{}", run.err);
}

#[test]
fn a_slot_table_leaves_a_block_with_no_by_line_or_an_unknown_by_value_to_the_other_checks() {
    // no `kind` line: only the missing field is said, and `p a` is not read as a `by` line; `z` is no value: only that is said
    let run = on_texts("slot_no_by", "check", SLOTS, "Item i1\n    p  a\n");
    assert_eq!(run.err.matches("error: ").count(), 1, "{}", run.err);
    assert!(run.err.starts_with("error: missing-field\n"), "{}", run.err);
    let run = on_texts(
        "slot_by_unknown",
        "check",
        SLOTS,
        "Item i1\n    kind  z\n    p  x\n",
    );
    assert_eq!(run.err.matches("error: ").count(), 1, "{}", run.err);
    assert!(run.err.starts_with("error: unknown-value\n"), "{}", run.err);
}

#[test]
fn three_slots_are_joined_with_commas_and_an_and() {
    let schema = "enum Kind: a | b\nclass Item\n    id  identifier\n    kind  Kind\n    p?  text\n    q?  text\n    r?  text\n    s?  text\n\
                  slots Item by kind: p | q | r | s\n    a  none\n    b  p q r\n";
    let data = "Item i1\n    kind  b\n    p  x\n    q  x\n    r  x\n    s  x\n";
    let run = on_texts("slot_join", "check", schema, data);
    assert_eq!(run.code, 1);
    assert!(
        run.err
            .contains("which uses `p`, `q` and `r` only, so it must have no `s` line."),
        "{}",
        run.err
    );
}

#[test]
fn the_pass_message_counts_in_the_singular() {
    let run = on_texts("pass_singular", "check", "class T\n    id  identifier\n", "T a\n");
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(
        run.out,
        format!("structure ok: 1 item in 1 file (1 T)\nchecked:      well-formed\n{NOT_CHECKED}")
    );
}

#[test]
fn show_of_data_with_no_requirement_says_so_and_exits_1() {
    let run = on_fixtures(&["show", "schema.veral", "ears/terms.veral"]);
    assert_eq!(run.code, 1);
    assert_eq!(run.out, "");
    assert!(
        run.err.contains("no Requirement found in the data files"),
        "{}",
        run.err
    );
}

#[test]
fn show_needs_the_status_and_the_system_word_to_have_no_mark() {
    for (from, to) in [
        ("status       Status", "status?      Status"),
        ("word        text", "word?       text"),
    ] {
        let schema = read("schema.veral");
        assert!(schema.contains(from), "`{from}` is in the schema");
        let dir = folder("show_marks", &[("schema.veral", &schema.replace(from, to))]);
        let data = read("ears/valid.veral");
        std::fs::write(dir.join("data.veral"), data).expect("a copy of the data");
        let run = run_in(&dir, &["show", "schema.veral", "data.veral"]);
        assert_eq!(run.code, 2, "{from}: {}", run.err);
        assert_eq!(run.out, "");
        assert!(run.err.contains("veral show needs"), "{}", run.err);
    }
}

// The worked example (`examples/password-reset.veral`) now has `serves` lines, which the shipped requirements schema of these
// fixtures does not have; it is checked with the outcome schema in `outcome.rs` (its test pins the pass message and `show`).
