//! The requirements schema the crate ships (`tests/fixtures/schema.veral`): its slot table (one line for each of the six EARS
//! patterns), its referenced-by rule (an approved requirement is verified by a scenario or waived), a valid file for every
//! pattern, one invalid file for each broken line, and the field names that are also keywords (`if`, `when`, `while`, `where`,
//! `then`). SPEC.md sections 3.1, 6 and 10.
use std::process::Command;
use veral_core::model::{Presence, parse_schema};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/veral-core/tests/fixtures");

/// What one run of the program gave.
struct Run {
    code: i32,
    out: String,
    err: String,
}

/// `veral check schema.veral <data>...`, with the fixtures folder as the working folder.
fn check(data: &[&str]) -> Run {
    let output = Command::new(env!("CARGO_BIN_EXE_veral"))
        .args(["check", "schema.veral"])
        .args(data)
        .current_dir(FIXTURES)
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

/// The slots of the group, and the six patterns with the schema line of their slot line and the slot each uses (none for
/// ubiquitous). `complex` is not here: it has its own two files.
const SLOTS: [&str; 4] = ["when", "while", "if", "where"];
const PATTERNS: [(&str, Option<&str>, usize); 5] = [
    ("ubiquitous", None, 41),
    ("event", Some("when"), 42),
    ("state", Some("while"), 43),
    ("unwanted", Some("if"), 44),
    ("optional", Some("where"), 45),
];

#[test]
fn the_valid_file_has_all_six_patterns_an_approved_scenario_and_an_approved_waiver_and_passes() {
    let text = read("ears/valid.veral");
    for pattern in ["ubiquitous", "event", "state", "unwanted", "optional", "complex"] {
        assert!(
            text.contains(&format!("    pattern    {pattern}\n")),
            "the valid file has no `{pattern}` requirement"
        );
    }
    assert!(
        text.contains("    waiver     "),
        "an approved requirement is waived in the valid file"
    );
    assert!(
        text.contains("    verifies   R-2\n"),
        "an approved requirement is verified in the valid file"
    );
    let run = check(&["ears/valid.veral"]);
    assert_eq!(run.code, 0, "stderr: {}", run.err);
    assert!(
        run.out.starts_with(
            "structure ok: 9 items in 1 file (1 Term, 6 Requirement, 2 Scenario)\nchecked:      "
        ),
        "{}",
        run.out
    );
    assert_eq!(run.err, "");
}

/// What the message of a slot fault says for a pattern and a slot, or `None` when the slot is the pattern's own.
fn forbidden(pattern: &str, own: Option<&str>, slot: &str) -> String {
    let uses = own.map_or_else(|| "no slot".to_string(), |own| format!("`{own}` only"));
    format!("has pattern {pattern}, which uses {uses}, so it must have no `{slot}` line.")
}

#[test]
fn each_line_of_the_slot_table_has_an_invalid_file_that_fails_on_exactly_that_line() {
    // 4 files that lack the slot the pattern needs and 16 that hold a slot it does not use: 20 files, each one fault
    let mut seen = 0;
    for (pattern, own, line) in PATTERNS {
        for slot in SLOTS {
            let (file, sentence) = if Some(slot) == own {
                (
                    format!("{pattern}-needs-{slot}"),
                    format!("has pattern {pattern}, which needs a `{slot}` line."),
                )
            } else {
                (format!("{pattern}-no-{slot}"), forbidden(pattern, own, slot))
            };
            let path = format!("ears/{file}.veral");
            let run = check(&["ears/terms.veral", &path]);
            assert_eq!(run.code, 1, "{path} must fail: {}", run.out);
            assert_eq!(
                run.err.matches("error: ").count(),
                1,
                "{path}: one fault only:\n{}",
                run.err
            );
            assert!(
                run.err.starts_with("error: rule-failed\n"),
                "{path}:\n{}",
                run.err
            );
            assert!(
                run.err.contains(&format!("Requirement R-1 {sentence}")),
                "{path}: want `{sentence}`:\n{}",
                run.err
            );
            assert!(
                run.err
                    .contains(&format!("  The slot line (schema line {line}):\n")),
                "{path} must name schema line {line}:\n{}",
                run.err
            );
            assert!(
                run.err.ends_with("1 problem in 1 file.\n"),
                "{path}:\n{}",
                run.err
            );
            seen += 1;
        }
    }
    assert_eq!(seen, 20);
}

#[test]
fn a_complex_requirement_needs_at_least_two_of_the_four_slots() {
    for (file, count) in [("complex-no-slot", 0), ("complex-one-slot", 1)] {
        let path = format!("ears/{file}.veral");
        let run = check(&["ears/terms.veral", &path]);
        assert_eq!(run.code, 1, "{path} must fail: {}", run.out);
        assert_eq!(run.err.matches("error: ").count(), 1, "{path}:\n{}", run.err);
        let sentence = format!(
            "Requirement R-1 has pattern complex, which needs at least 2 of `when`, `while`, `if`, `where`; it has {count}."
        );
        assert!(run.err.contains(&sentence), "{path}:\n{}", run.err);
        assert!(
            run.err
                .contains("  The slot line (schema line 46):\n      complex     at least 2\n"),
            "{}",
            run.err
        );
    }
}

#[test]
fn an_approved_requirement_needs_a_scenario_that_verifies_it_or_a_waiver() {
    let sentence = "Requirement R-1 is approved, so some Scenario must refer to it in `verifies`, or it needs a `waiver` line.";
    // nothing refers to it, and a scenario that verifies another requirement does not help
    for file in ["approved-needs-reference", "approved-other-referenced"] {
        let path = format!("ears/{file}.veral");
        let run = check(&["ears/terms.veral", &path]);
        assert_eq!(run.code, 1, "{path} must fail: {}", run.out);
        assert!(
            run.err.starts_with("error: rule-failed\n"),
            "{path}:\n{}",
            run.err
        );
        assert!(run.err.contains(sentence), "{path}:\n{}", run.err);
        assert!(
            run.err.contains("  The rule (schema line 48):\n"),
            "{path}:\n{}",
            run.err
        );
        assert!(
            run.err.ends_with("1 problem in 1 file.\n"),
            "{path}:\n{}",
            run.err
        );
    }
}

#[test]
fn a_scenario_that_verifies_nothing_is_a_missing_field_and_an_unknown_requirement_is_an_unknown_term() {
    let run = check(&["ears/terms.veral", "ears/scenario-no-verifies.veral"]);
    assert_eq!(run.code, 1);
    assert!(run.err.starts_with("error: missing-field\n"), "{}", run.err);
    assert!(
        run.err.contains("Scenario S-1 has no `verifies` line."),
        "{}",
        run.err
    );
    assert!(
        run.err
            .contains("The schema needs at least one `verifies` line (schema line 35)."),
        "{}",
        run.err
    );
    let run = check(&["ears/terms.veral", "ears/unknown-requirement.veral"]);
    assert_eq!(run.code, 1);
    assert!(run.err.starts_with("error: unknown-term\n"), "{}", run.err);
    assert!(
        run.err.contains("ears/unknown-requirement.veral:2:16"),
        "{}",
        run.err
    );
    assert!(
        run.err.contains("No Requirement is called `R-99`."),
        "{}",
        run.err
    );
    assert!(
        run.err.contains("No Requirement is defined in the files given."),
        "{}",
        run.err
    );
}

#[test]
fn a_file_with_comments_passes() {
    let run = check(&["comments.veral"]);
    assert_eq!(run.code, 0, "{}", run.err);
    assert!(
        run.out
            .starts_with("structure ok: 2 items in 1 file (1 Term, 1 Requirement)\n"),
        "{}",
        run.out
    );
}

#[test]
fn a_field_named_if_works_in_the_declaration_the_data_and_a_rule() {
    // declaration: `if?  text` in Requirement; data: `if` lines in valid.veral (it passes); slot table: `if` is a slot
    let model = parse_schema("schema.veral", &read("schema.veral")).expect("the schema reads");
    let requirement = model
        .classes
        .iter()
        .find(|class| class.name == "Requirement")
        .expect("class");
    assert!(requirement.fields.iter().any(|field| field.name == "if"));
    assert!(model.slot_tables[0].group.contains(&"if".to_string()));
    assert!(read("ears/valid.veral").contains("    if         Placeholder condition A\n"));
    let run = check(&["ears/valid.veral"]);
    assert_eq!(run.code, 0, "{}", run.err);
    // and the other direction: `if` as the condition's field and as a field to be empty
    let both = parse_schema(
        "if.veral",
        "class T\n    id    identifier\n    if?   text\n    x?    text\nrule T: if if = a then x not empty\nrule T: if x = a then if empty\n",
    )
    .expect("the schema reads");
    assert_eq!(both.rules[0].when_field, "if");
    assert_eq!(both.rules[1].then_field, "if");
    assert_eq!(both.rules[1].presence, Presence::Empty);
}

#[test]
fn when_while_where_and_then_are_field_names_in_declarations_data_and_rules() {
    let model = parse_schema("schema.veral", &read("schema.veral")).expect("the schema reads");
    let names = |class: &str| -> Vec<String> {
        model
            .classes
            .iter()
            .find(|c| c.name == class)
            .map(|c| c.fields.iter().map(|f| f.name.clone()).collect())
            .expect("class")
    };
    for name in ["when", "while", "if", "where"] {
        assert!(
            names("Requirement").contains(&name.to_string()),
            "Requirement.{name}"
        );
    }
    for name in ["when", "then", "given"] {
        assert!(names("Scenario").contains(&name.to_string()), "Scenario.{name}");
    }
    let valid = read("ears/valid.veral");
    for line in [
        "    when       ",
        "    while      ",
        "    where      ",
        "    then       ",
    ] {
        assert!(
            valid.contains(line),
            "the valid data has a `{}` line",
            line.trim()
        );
    }
    // the rule grammar is positional: a field may be called by any keyword of the rule, and the form is told by the position of
    // `empty` and `not`, never by the field's name
    let tricky = parse_schema(
        "tricky.veral",
        "class T\n    id    identifier\n    not?  text\n    empty?  text\n    then?  text\n    x?  text\n\
         rule T: if then = then then then not empty\n\
         rule T: if x = a then not empty\n\
         rule T: if x = a then not not empty\n\
         rule T: if x = a then empty empty\n\
         rule T: if x = a then empty not empty\n",
    )
    .expect("the schema reads");
    let seen: Vec<(&str, &str, &str, Presence)> = tricky
        .rules
        .iter()
        .map(|r| {
            (
                r.when_field.as_str(),
                r.value.as_str(),
                r.then_field.as_str(),
                r.presence,
            )
        })
        .collect();
    assert_eq!(
        seen,
        [
            ("then", "then", "then", Presence::NotEmpty),
            ("x", "a", "not", Presence::Empty),
            ("x", "a", "not", Presence::NotEmpty),
            ("x", "a", "empty", Presence::Empty),
            ("x", "a", "empty", Presence::NotEmpty),
        ]
    );
}
