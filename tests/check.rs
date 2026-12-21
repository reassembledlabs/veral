//! Runs the built `veral` program on the fixtures in `tests/fixtures/` and checks its exit code and its messages.
//! One test (or more) for each check of the spec's table, each named after the check; the five messages of the step-0 page
//! are asserted whole.
use std::process::Command;

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/veral-core/tests/fixtures");

/// What `veral check schema.veral good.veral` prints: all three lines of the pass message.
const GOOD_PASS: &str = "structure ok: 4 items in 1 file (2 Term, 2 Requirement)\n\
checked:      well-formed; references resolve; ids match their patterns; 1 slot table; 1 referenced-by rule\n\
not checked:  requirements agreeing with each other; slot text matching the glossary; scenarios fitting their requirement; meaning per pattern\n";

/// What one run of the program gave.
struct Run {
    code: i32,
    out: String,
    err: String,
}

/// Runs `veral <args>` with the fixtures folder as the working folder, so that messages show the plain file names.
fn veral(args: &[&str]) -> Run {
    let output = Command::new(env!("CARGO_BIN_EXE_veral"))
        .args(args)
        .current_dir(FIXTURES)
        .output()
        .expect("the veral program starts");
    Run {
        code: output.status.code().expect("the program ends with an exit code"),
        out: String::from_utf8(output.stdout).expect("stdout is text"),
        err: String::from_utf8(output.stderr).expect("stderr is text"),
    }
}

/// `veral check <schema> <data>...`
fn check_with(schema: &str, data: &[&str]) -> Run {
    let mut args = vec!["check", schema];
    args.extend_from_slice(data);
    veral(&args)
}

/// `veral check schema.veral <data>...`
fn check(data: &[&str]) -> Run {
    check_with("schema.veral", data)
}

/// The line of carets under a fault, as the step-0 page lays it out: the gutter is as wide as the line number.
fn marks(width: usize, col: usize, len: usize) -> String {
    format!(
        "  {} | {}{}",
        " ".repeat(width),
        " ".repeat(col - 1),
        "^".repeat(len)
    )
}

/// The part of the messages that is about one place, for example `close.veral:8:`.
fn message_at<'a>(err: &'a str, place: &str) -> &'a str {
    err.split("error: ")
        .find(|message| message.contains(place))
        .unwrap_or_else(|| panic!("no message at {place} in:\n{err}"))
}

#[test]
fn a_good_file_passes_with_exit_0() {
    let run = check(&["good.veral"]);
    assert_eq!(run.code, 0, "stderr: {}", run.err);
    assert_eq!(run.out, GOOD_PASS);
    assert_eq!(run.err, "");
}

#[test]
fn the_five_broken_files_all_fail_with_exit_1() {
    let broken = [
        ("unknown_field.veral", "error: unknown-field"),
        ("unknown_term.veral", "error: unknown-term"),
        ("bad_id.veral", "error: bad-id"),
        ("rule_failed.veral", "error: rule-failed"),
        ("unknown_value.veral", "error: unknown-value"),
    ];
    for (file, name) in broken {
        let run = check(&[file]);
        assert_eq!(run.code, 1, "{file} must not pass");
        assert!(run.err.starts_with(name), "{file}: {}", run.err);
        assert_eq!(run.out, "", "{file}: nothing is printed as passing");
    }
}

#[test]
fn unknown_field_is_reported_with_place_and_suggestion() {
    let run = check(&["unknown_field.veral"]);
    let want = [
        "error: unknown-field".to_string(),
        "  unknown_field.veral:5:5".to_string(),
        "  The class Term has no field called `meening`.".to_string(),
        String::new(),
        "  5 |     meening    A placeholder meaning.".to_string(),
        marks(1, 5, 7),
        String::new(),
        "  Fields of Term: id, word, kind, meaning, broader, see_also".to_string(),
        "  Did you mean `meaning`?".to_string(),
        String::new(),
        "1 problem in 1 file.".to_string(),
        String::new(),
    ]
    .join("\n");
    assert_eq!(run.code, 1);
    assert_eq!(run.err, want);
}

#[test]
fn unknown_term_is_reported_with_the_terms_defined() {
    let run = check(&["unknown_term.veral"]);
    let want = [
        "error: unknown-term".to_string(),
        "  unknown_term.veral:17:16".to_string(),
        "  No Term is called `requirment`.".to_string(),
        String::new(),
        "  17 |     uses       requirment".to_string(),
        marks(2, 16, 10),
        String::new(),
        "  Defined Term ids: requirement, scenario".to_string(),
        "  Did you mean `requirement`?".to_string(),
        String::new(),
        "1 problem in 1 file.".to_string(),
        String::new(),
    ]
    .join("\n");
    assert_eq!(run.code, 1);
    assert_eq!(run.err, want);
}

#[test]
fn bad_id_is_reported_for_an_id_off_the_pattern() {
    let run = check(&["bad_id.veral"]);
    let want = [
        "error: bad-id".to_string(),
        "  bad_id.veral:19:13".to_string(),
        "  `R-x` is not a valid id for a Requirement.".to_string(),
        String::new(),
        "  19 | Requirement R-x".to_string(),
        marks(2, 13, 3),
        String::new(),
        "  Expected: an id that matches /R-[0-9]+/ (schema line 15)".to_string(),
        "  Ids look like `R-1`.".to_string(),
        String::new(),
        "1 problem in 1 file.".to_string(),
        String::new(),
    ]
    .join("\n");
    assert_eq!(run.code, 1);
    assert_eq!(run.err, want);
}

#[test]
fn rule_failed_is_reported_for_an_approved_requirement_with_no_scenario_and_no_waiver() {
    let run = check(&["rule_failed.veral"]);
    let want = [
        "error: rule-failed".to_string(),
        "  rule_failed.veral:24:5".to_string(),
        "  Requirement R-2 is approved, so some Scenario must refer to it in `verifies`, or it needs a `waiver` line."
            .to_string(),
        String::new(),
        "  24 |     status     approved".to_string(),
        marks(2, 5, 19),
        String::new(),
        "  The rule (schema line 48):".to_string(),
        "      if status = approved then referenced by Scenario.verifies or waiver not empty".to_string(),
        "  Add a `waiver` line, or a Scenario with a `verifies` line for R-2, or set `status` to one of: draft, retired."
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
fn unknown_value_is_reported_with_the_list_and_a_suggestion() {
    let run = check(&["unknown_value.veral"]);
    let want = [
        "error: unknown-value".to_string(),
        "  unknown_value.veral:3:16".to_string(),
        "  `thng` is not a value of TermKind.".to_string(),
        String::new(),
        "  3 |     kind       thng".to_string(),
        marks(1, 16, 4),
        String::new(),
        "  Expected one of: thing, state, event, action, relation".to_string(),
        "  Did you mean `thing`?".to_string(),
        String::new(),
        "1 problem in 1 file.".to_string(),
        String::new(),
    ]
    .join("\n");
    assert_eq!(run.code, 1);
    assert_eq!(run.err, want);
}

#[test]
fn missing_field_is_reported_for_a_required_field() {
    let run = check(&["missing_field.veral"]);
    assert_eq!(run.code, 1);
    let message = message_at(&run.err, "missing_field.veral:19:1");
    assert!(message.starts_with("missing-field\n"), "{message}");
    assert!(
        message.contains("Requirement R-2 has no `response` line."),
        "{message}"
    );
    assert!(run.err.ends_with("1 problem in 1 file.\n"), "{}", run.err);
}

#[test]
fn missing_field_is_reported_for_an_absent_one_or_more_field() {
    let run = check(&["missing_one_or_more.veral"]);
    assert_eq!(run.code, 1);
    let message = message_at(&run.err, "missing_one_or_more.veral:19:1");
    assert!(message.starts_with("missing-field\n"), "{message}");
    assert!(
        message.contains("Requirement R-2 has no `uses` line."),
        "{message}"
    );
    assert!(message.contains("at least one"), "{message}");
}

#[test]
fn repeated_field_is_reported_for_a_field_without_many() {
    let run = check(&["repeated_field.veral"]);
    assert_eq!(run.code, 1);
    let message = message_at(&run.err, "repeated_field.veral:25:5");
    assert!(message.starts_with("repeated-field\n"), "{message}");
    assert!(
        message.contains("`status` is given more than once, but it takes one value."),
        "{message}"
    );
    assert!(run.err.ends_with("1 problem in 1 file.\n"), "{}", run.err);
}

#[test]
fn unknown_class_is_reported_for_a_header_naming_no_class() {
    let run = check(&["unknown_class.veral"]);
    assert_eq!(run.code, 1);
    let message = message_at(&run.err, "unknown_class.veral:19:1");
    assert!(message.starts_with("unknown-class\n"), "{message}");
    assert!(message.contains("No class is called `Termm`."), "{message}");
    assert!(
        message.contains("Classes: Term, Requirement, Scenario"),
        "{message}"
    );
    assert!(message.contains("Did you mean `Term`?"), "{message}");
    assert!(
        run.err.ends_with("1 problem in 1 file.\n"),
        "the fields of the block are not read: {}",
        run.err
    );
}

#[test]
fn bad_id_is_reported_for_a_duplicate_id() {
    let run = check(&["duplicate_id.veral"]);
    assert_eq!(run.code, 1);
    let message = message_at(&run.err, "duplicate_id.veral:19:13");
    assert!(message.starts_with("bad-id\n"), "{message}");
    assert!(
        message.contains("`R-1` is already the id of a Requirement (line 11 of duplicate_id.veral)."),
        "{message}"
    );
    assert!(run.err.ends_with("1 problem in 1 file.\n"), "{}", run.err);
}

#[test]
fn a_duplicate_id_is_found_across_data_files() {
    let run = check(&[
        "cross_terms.veral",
        "cross_requirements.veral",
        "cross_requirements.veral",
    ]);
    assert_eq!(run.code, 1);
    assert_eq!(run.err.matches("error: bad-id").count(), 2, "{}", run.err);
    assert!(run.err.contains("cross_requirements.veral:1:13"), "{}", run.err);
    assert!(
        run.err.contains("(line 1 of cross_requirements.veral)"),
        "{}",
        run.err
    );
    assert!(run.err.ends_with("2 problems in 1 file.\n"), "{}", run.err);
}

#[test]
fn syntax_is_reported_for_a_tab() {
    let run = check(&["syntax_tab.veral"]);
    assert_eq!(run.code, 1);
    let message = message_at(&run.err, "syntax_tab.veral:12:1");
    assert!(message.starts_with("syntax\n"), "{message}");
    assert!(message.contains("A tab is not allowed"), "{message}");
}

#[test]
fn syntax_is_reported_for_an_indent_that_is_not_0_4_or_8_spaces() {
    let run = check(&["syntax_indent.veral"]);
    let want = [
        "error: syntax".to_string(),
        "  syntax_indent.veral:4:1".to_string(),
        "  The indent is 2 spaces; a line starts with 0, 4 or 8 spaces.".to_string(),
        String::new(),
        "  4 |   meaning    A placeholder meaning.".to_string(),
        marks(1, 1, 2),
        String::new(),
        "  Expected: 0 spaces for a block header or a declaration, 4 for a field line, 8 for a continuation line."
            .to_string(),
        String::new(),
        "1 problem in 1 file.".to_string(),
        String::new(),
    ]
    .join("\n");
    assert_eq!(run.code, 1);
    assert_eq!(
        run.err, want,
        "the second bad indent (line 5) is not reached: the parser stops at the first"
    );
}

#[test]
fn syntax_is_reported_for_a_header_without_an_id() {
    let run = check(&["syntax_header.veral"]);
    assert_eq!(run.code, 1);
    let message = message_at(&run.err, "syntax_header.veral:6:1");
    assert!(message.starts_with("syntax\n"), "{message}");
    assert!(
        message.contains("A block starts with a class name and an id."),
        "{message}"
    );
}

#[test]
fn syntax_is_reported_for_a_field_line_with_no_block_above_it() {
    let run = check(&["syntax_orphan.veral"]);
    assert_eq!(run.code, 1);
    let message = message_at(&run.err, "syntax_orphan.veral:1:5");
    assert!(message.starts_with("syntax\n"), "{message}");
    assert!(
        message.contains("A field line needs a block header above it."),
        "{message}"
    );
}

#[test]
fn the_parser_stops_at_the_first_syntax_error_but_faults_before_it_are_listed() {
    let run = check(&["syntax_tab.veral"]);
    assert_eq!(run.code, 1);
    assert!(
        run.err.contains("syntax_tab.veral:3:16"),
        "the unknown value before the tab is listed: {}",
        run.err
    );
    assert!(
        !run.err.contains("unknown-field"),
        "the line after the tab is not read: {}",
        run.err
    );
    assert!(run.err.ends_with("2 problems in 1 file.\n"), "{}", run.err);
}

#[test]
fn every_check_fault_is_listed_in_file_order() {
    let run = check(&["two_faults.veral"]);
    assert_eq!(run.code, 1);
    let first = run
        .err
        .find("two_faults.veral:3:16")
        .expect("the unknown value is listed");
    let second = run
        .err
        .find("two_faults.veral:17:16")
        .expect("the unknown term is listed");
    assert!(first < second, "{}", run.err);
    assert!(run.err.contains("error: unknown-value"), "{}", run.err);
    assert!(run.err.contains("error: unknown-term"), "{}", run.err);
    assert!(run.err.ends_with("2 problems in 1 file.\n"), "{}", run.err);
}

#[test]
fn faults_are_counted_by_the_file_they_are_in() {
    let run = check(&["many_a.veral", "many_b.veral", "many_c.veral"]);
    assert_eq!(run.code, 1);
    let first = run
        .err
        .find("many_a.veral:3:16")
        .expect("the fault in the first file is listed");
    let second = run
        .err
        .find("many_b.veral:2:16")
        .expect("the fault in the second file is listed");
    assert!(first < second, "{}", run.err);
    assert!(run.err.ends_with("2 problems in 2 files.\n"), "{}", run.err);
}

#[test]
fn a_term_may_be_defined_in_another_data_file() {
    let run = check(&["cross_terms.veral", "cross_requirements.veral"]);
    assert_eq!(run.code, 0, "stderr: {}", run.err);
    assert_eq!(run.out, GOOD_PASS.replace("1 file", "2 files"));
}

#[test]
fn a_reference_needs_its_term_in_some_file_that_is_passed() {
    let run = check(&["cross_requirements.veral"]);
    assert_eq!(run.code, 1);
    // each of the two requirements names a `system` and a `uses` term, so four references have no Term
    assert_eq!(run.err.matches("error: unknown-term").count(), 4, "{}", run.err);
    assert!(
        run.err.contains("No Term is called `requirement`."),
        "{}",
        run.err
    );
    assert!(
        run.err.contains("No Term is defined in the files given."),
        "{}",
        run.err
    );
}

#[test]
fn a_continuation_line_joins_the_text_with_one_space() {
    let run = check(&["continuation_joined.veral"]);
    assert_eq!(run.code, 1);
    let message = message_at(&run.err, "continuation_joined.veral:3:16");
    assert!(
        message.contains("`no pe` is not a value of TermKind."),
        "{message}"
    );
}

#[test]
fn the_id_is_written_on_the_header_and_not_as_a_field() {
    let run = check(&["id_line.veral"]);
    assert_eq!(run.code, 1);
    let message = message_at(&run.err, "id_line.veral:2:5");
    assert!(message.starts_with("unknown-field\n"), "{message}");
    assert!(
        message.contains("An id is written on the first line of a block, not as a field."),
        "{message}"
    );
}

#[test]
fn a_suggestion_is_offered_only_when_exactly_one_name_is_within_distance_2() {
    let run = check_with("close_schema.veral", &["close.veral"]);
    assert_eq!(run.code, 1);
    let two_close = message_at(&run.err, "close.veral:2:");
    assert!(
        !two_close.contains("Did you mean"),
        "`ac` is 1 from both `aa` and `ab`: {two_close}"
    );
    let none_close = message_at(&run.err, "close.veral:5:");
    assert!(!none_close.contains("Did you mean"), "{none_close}");
    let at_two = message_at(&run.err, "close.veral:8:");
    assert!(at_two.contains("Did you mean `alpha`?"), "{at_two}");
    let at_three = message_at(&run.err, "close.veral:11:");
    assert!(
        !at_three.contains("Did you mean"),
        "`alxxx` is 3 from `alpha`: {at_three}"
    );
    assert!(run.err.ends_with("4 problems in 1 file.\n"), "{}", run.err);
}

#[test]
fn a_schema_that_does_not_read_is_a_syntax_fault_and_no_data_is_checked() {
    let run = check_with("schema_syntax.veral", &["unknown_field.veral"]);
    assert_eq!(run.code, 1);
    let message = message_at(&run.err, "schema_syntax.veral:3:1");
    assert!(message.starts_with("syntax\n"), "{message}");
    assert!(message.contains("Did you mean `class`?"), "{message}");
    assert!(
        run.err.ends_with("1 problem in 1 file.\n"),
        "the data file is not checked: {}",
        run.err
    );
}

#[test]
fn a_field_type_that_names_nothing_is_unknown_class() {
    let run = check_with("schema_unknown_type.veral", &["good.veral"]);
    assert_eq!(run.code, 1);
    let message = message_at(&run.err, "schema_unknown_type.veral:3:16");
    assert!(message.starts_with("unknown-class\n"), "{message}");
    assert!(
        message.contains("No type, enum or class is called `Termm`."),
        "{message}"
    );
    assert!(message.contains("Did you mean `Term`?"), "{message}");
}

#[test]
fn a_rule_naming_a_field_the_class_lacks_is_unknown_field() {
    let run = check_with("schema_rule_field.veral", &["good.veral"]);
    assert_eq!(run.code, 1);
    let message = message_at(&run.err, "schema_rule_field.veral:8:22");
    assert!(message.starts_with("unknown-field\n"), "{message}");
    assert!(message.contains("Did you mean `status`?"), "{message}");
}

#[test]
fn a_rule_of_any_other_form_is_a_syntax_fault() {
    let run = check_with("schema_rule_form.veral", &["good.veral"]);
    assert_eq!(run.code, 1);
    let message = message_at(&run.err, "schema_rule_form.veral:8:");
    assert!(message.starts_with("syntax\n"), "{message}");
    assert!(
        message.contains("rule <Class>: if <field> = <value> then <field> not empty"),
        "the one form of a rule is shown: {message}"
    );
}

#[test]
fn a_class_with_no_id_field_is_missing_field() {
    let run = check_with("schema_no_id.veral", &["good.veral"]);
    assert_eq!(run.code, 1);
    let message = message_at(&run.err, "schema_no_id.veral:1:7");
    assert!(message.starts_with("missing-field\n"), "{message}");
    assert!(message.contains("The class Term has no `id` field."), "{message}");
}

#[test]
fn exit_2_when_a_file_cannot_be_read_and_nothing_is_checked() {
    let run = check(&["unknown_field.veral", "no_such_file.veral"]);
    assert_eq!(run.code, 2);
    assert!(
        run.err.starts_with("veral: cannot read `no_such_file.veral`"),
        "{}",
        run.err
    );
    assert!(
        !run.err.contains("error: unknown-field"),
        "no check ran: {}",
        run.err
    );
    assert_eq!(run.out, "");
}

#[test]
fn exit_2_when_the_schema_cannot_be_read() {
    let run = check_with("no_such_schema.veral", &["good.veral"]);
    assert_eq!(run.code, 2);
    assert!(
        run.err.starts_with("veral: cannot read `no_such_schema.veral`"),
        "{}",
        run.err
    );
}

#[test]
fn exit_2_for_bad_arguments() {
    for args in [
        vec![],
        vec!["check"],
        vec!["check", "schema.veral"],
        vec!["bogus", "schema.veral", "good.veral"],
    ] {
        let run = veral(&args);
        assert_eq!(run.code, 2, "{args:?}");
        assert!(run.err.contains("usage: veral"), "{args:?}: {}", run.err);
        assert_eq!(run.out, "", "{args:?}");
    }
}

#[test]
fn exit_2_when_the_data_files_hold_no_item_because_a_check_of_nothing_is_not_a_pass() {
    let run = check(&["empty.veral"]);
    assert_eq!(run.code, 2);
    assert!(run.err.contains("no item"), "{}", run.err);
    assert_eq!(run.out, "");
}

// ---- the pattern anchor, the zero-items exit, the one-candidate rule, finished blocks, characters ----

#[test]
fn an_id_pattern_matches_the_whole_id_and_not_a_part_of_it() {
    let run = check(&["bad_id_unanchored.veral"]);
    assert_eq!(
        run.code, 1,
        "`XR-2` and `R-3x` must not pass `/R-[0-9]+/`: {}",
        run.out
    );
    assert_eq!(run.err.matches("error: bad-id").count(), 2, "{}", run.err);
    let before = message_at(&run.err, "bad_id_unanchored.veral:19:13");
    assert!(
        before.contains("`XR-2` is not a valid id for a Requirement."),
        "{before}"
    );
    let after = message_at(&run.err, "bad_id_unanchored.veral:27:13");
    assert!(
        after.contains("`R-3x` is not a valid id for a Requirement."),
        "{after}"
    );
}

#[test]
fn a_pattern_with_an_unbalanced_parenthesis_is_not_read_so_it_cannot_loosen_the_anchor() {
    let run = check_with("schema_pattern_paren.veral", &["good.veral"]);
    assert_eq!(run.code, 1);
    let message = message_at(&run.err, "schema_pattern_paren.veral:2:22");
    assert!(message.starts_with("syntax\n"), "{message}");
    assert!(
        message.contains("This is not a pattern the language can read."),
        "{message}"
    );
}

#[test]
fn a_pattern_that_does_not_compile_is_a_syntax_fault() {
    let run = check_with("schema_pattern_bad.veral", &["good.veral"]);
    assert_eq!(run.code, 1);
    let message = message_at(&run.err, "schema_pattern_bad.veral:2:22");
    assert!(message.starts_with("syntax\n"), "{message}");
    assert!(
        message.contains("This is not a pattern the language can read."),
        "{message}"
    );
}

#[test]
fn a_pattern_without_its_closing_slash_is_a_syntax_fault() {
    let run = check_with("schema_pattern_open.veral", &["good.veral"]);
    assert_eq!(run.code, 1);
    let message = message_at(&run.err, "schema_pattern_open.veral:2:22");
    assert!(
        message.contains("A pattern is written between slashes."),
        "{message}"
    );
}

#[test]
fn columns_and_marks_count_characters_not_bytes_in_an_id() {
    let run = check(&["unicode_id.veral"]);
    assert_eq!(run.code, 1);
    let message = message_at(&run.err, "unicode_id.veral:19:13");
    assert!(message.starts_with("bad-id\n"), "{message}");
    let quoted = format!("  19 | Requirement R-\u{e9}2\n{}\n", marks(2, 13, 4));
    assert!(
        message.contains(&quoted),
        "four characters are marked, from column 13: {message}"
    );
}

#[test]
fn the_column_of_a_tab_after_a_multi_byte_character_counts_characters() {
    let run = check(&["unicode_tab.veral"]);
    let want = [
        "error: syntax".to_string(),
        "  unicode_tab.veral:4:27".to_string(),
        "  A tab is not allowed; indent with spaces.".to_string(),
        String::new(),
        "  4 |     meaning    Pl\u{e1}ceholder\u{2192}x".to_string(),
        marks(1, 27, 1),
        String::new(),
        "  Expected: a line starts with 0, 4 or 8 spaces, and no tab is used.".to_string(),
        String::new(),
        "1 problem in 1 file.".to_string(),
        String::new(),
    ]
    .join("\n");
    assert_eq!(run.code, 1);
    assert_eq!(run.err, want);
}

#[test]
fn the_column_of_a_word_after_a_multi_byte_word_in_a_rule_counts_characters() {
    let run = check_with("schema_rule_unicode.veral", &["good.veral"]);
    assert_eq!(run.code, 1);
    let message = message_at(&run.err, "schema_rule_unicode.veral:8:38");
    assert!(message.starts_with("unknown-field\n"), "{message}");
    let quoted = format!(
        "  8 | rule Requirement: if status = \u{e4} then scenariox not empty\n{}\n",
        marks(1, 38, 9)
    );
    assert!(message.contains(&quoted), "{message}");
    let value = message_at(&run.err, "schema_rule_unicode.veral:8:31");
    assert!(value.starts_with("unknown-value\n"), "{value}");
}

#[test]
fn a_rule_that_ends_too_soon_is_a_syntax_fault_after_its_last_word() {
    let run = check_with("schema_rule_short.veral", &["good.veral"]);
    assert_eq!(run.code, 1);
    let message = message_at(&run.err, "schema_rule_short.veral:8:54");
    assert!(message.starts_with("syntax\n"), "{message}");
    assert!(message.contains("The rule ends too soon."), "{message}");
}

#[test]
fn an_enum_with_a_missing_value_is_a_syntax_fault() {
    let run = check_with("schema_enum_bad.veral", &["good.veral"]);
    assert_eq!(run.code, 1);
    let message = message_at(&run.err, "schema_enum_bad.veral:1:16");
    assert!(
        message.contains("A value of the enum is missing here."),
        "{message}"
    );
}

#[test]
fn a_class_line_with_more_than_a_name_is_a_syntax_fault() {
    let run = check_with("schema_class_bad.veral", &["good.veral"]);
    assert_eq!(run.code, 1);
    let message = message_at(&run.err, "schema_class_bad.veral:1:7");
    assert!(
        message.contains("A class line is `class` and a name."),
        "{message}"
    );
}

#[test]
fn a_field_line_with_no_value_is_a_syntax_fault() {
    let run = check(&["no_value.veral"]);
    assert_eq!(run.code, 1);
    let message = message_at(&run.err, "no_value.veral:2:5");
    assert!(message.starts_with("syntax\n"), "{message}");
    assert!(message.contains("The field `word` has no value."), "{message}");
}

#[test]
fn a_deeper_line_right_after_a_header_is_a_syntax_fault_and_no_field_is_reported_missing() {
    let run = check(&["syntax_stray_continuation.veral"]);
    assert_eq!(run.code, 1);
    let message = message_at(&run.err, "syntax_stray_continuation.veral:2:9");
    assert!(
        message.contains("This line continues a field, but no field line is above it."),
        "{message}"
    );
    assert!(
        !run.err.contains("missing-field"),
        "the block was not finished: {}",
        run.err
    );
    assert!(run.err.ends_with("1 problem in 1 file.\n"), "{}", run.err);
}

#[test]
fn a_syntax_fault_on_a_new_block_leaves_the_finished_block_before_it_checked() {
    let run = check(&["syntax_after_finished.veral"]);
    assert_eq!(run.code, 1);
    let rule = message_at(&run.err, "syntax_after_finished.veral:24:5");
    assert!(
        rule.starts_with("rule-failed\n"),
        "the block before the tab is finished: {rule}"
    );
    let syntax = message_at(&run.err, "syntax_after_finished.veral:27:12");
    assert!(syntax.starts_with("syntax\n"), "{syntax}");
    assert!(run.err.ends_with("2 problems in 1 file.\n"), "{}", run.err);
}

#[test]
fn exit_2_when_a_file_is_not_text() {
    let dir = std::env::temp_dir().join(format!("veral-v0-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a temporary folder");
    let file = dir.join("bytes.veral");
    std::fs::write(&file, [0xff, 0xfe, 0x41]).expect("a file of bytes that are not text");
    let run = check(&[file.to_str().expect("the path is text")]);
    std::fs::remove_dir_all(&dir).expect("the temporary folder goes");
    assert_eq!(run.code, 2);
    assert!(run.err.starts_with("veral: cannot read"), "{}", run.err);
    assert_eq!(run.out, "");
}

// ---- v0.1 rigor pass (SPEC.md section 8: O10, O12, O13, O14) ----

/// Runs `veral check schema.veral <a file with this text>` where the file is in the system temporary folder (for text that the
/// file-writing tools of the build cannot hold, such as a no-break space), and returns the run and the path it was given.
fn check_text(file_name: &str, text: &str) -> (Run, String) {
    let dir = std::env::temp_dir().join(format!("veral-v0-test-{}-{file_name}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a temporary folder");
    let file = dir.join(file_name);
    std::fs::write(&file, text).expect("the file is written");
    let path = file.to_str().expect("the path is text").to_string();
    let run = check(&[&path]);
    std::fs::remove_dir_all(&dir).expect("the temporary folder goes");
    (run, path)
}

#[test]
fn only_the_space_separates_so_any_other_whitespace_character_is_a_syntax_fault_like_a_tab() {
    let text = "Term requirement\n    word       requirement\n    kind       thing\n    meaning    Pl\u{a0}ceholder\n";
    let (run, path) = check_text("no_break_space.veral", text);
    assert_eq!(run.code, 1);
    let message = message_at(&run.err, &format!("{path}:4:18"));
    assert!(message.starts_with("syntax\n"), "{message}");
    assert!(
        message.contains("The character U+00A0 is not allowed; only the space separates."),
        "{message}"
    );
    assert!(
        message.contains(
            "Expected: spaces only: a space separates words, and a line starts with 0, 4 or 8 spaces."
        ),
        "{message}"
    );
    assert!(run.err.ends_with("1 problem in 1 file.\n"), "{}", run.err);
    let (blank, path) = check_text(
        "wide_space_line.veral",
        "Term requirement\n\u{2003}\n    word       requirement\n",
    );
    assert_eq!(
        blank.code, 1,
        "a line of only another whitespace character is not an empty line"
    );
    let message = message_at(&blank.err, &format!("{path}:2:1"));
    assert!(
        message.contains("The character U+2003 is not allowed"),
        "{message}"
    );
}

#[test]
fn a_leading_byte_order_mark_is_skipped_silently() {
    let run = check(&["bom.veral"]);
    assert_eq!(run.code, 1);
    assert!(
        !run.err.contains("unknown-class"),
        "the mark is not part of the first word: {}",
        run.err
    );
    let message = message_at(&run.err, "bom.veral:3:16");
    assert!(message.starts_with("unknown-value\n"), "{message}");
    assert!(run.err.ends_with("1 problem in 1 file.\n"), "{}", run.err);
}

#[test]
fn a_continued_value_is_marked_on_every_line_it_covers() {
    // SPEC.md O13
    let run = check(&["continuation_joined.veral"]);
    let want = [
        "error: unknown-value".to_string(),
        "  continuation_joined.veral:3:16".to_string(),
        "  `no pe` is not a value of TermKind.".to_string(),
        String::new(),
        "  3 |     kind       no".to_string(),
        marks(1, 16, 2),
        "  4 |         pe".to_string(),
        marks(1, 9, 2),
        String::new(),
        "  Expected one of: thing, state, event, action, relation".to_string(),
        String::new(),
        "1 problem in 1 file.".to_string(),
        String::new(),
    ]
    .join("\n");
    assert_eq!(run.code, 1);
    assert_eq!(run.err, want);
}

#[test]
fn an_id_is_one_word_and_a_second_word_on_a_header_line_is_named_in_a_syntax_fault() {
    let run = check(&["id_two_words.veral"]);
    let want = [
        "error: syntax".to_string(),
        "  id_two_words.veral:1:18".to_string(),
        "  `extra` is a second word on a header line; an id is one word.".to_string(),
        String::new(),
        "  1 | Term requirement extra".to_string(),
        marks(1, 18, 5),
        String::new(),
        "  Expected: <Class> <id>, with the id as one word.".to_string(),
        String::new(),
        "1 problem in 1 file.".to_string(),
        String::new(),
    ]
    .join("\n");
    assert_eq!(run.code, 1);
    assert_eq!(run.err, want);
}

#[test]
fn a_line_of_8_spaces_in_a_schema_says_a_schema_has_no_value_to_continue() {
    // SPEC.md J1, O7: the three depths are 0, 4 and 8; a schema has no continuation lines
    let run = check_with("schema_continuation.veral", &["good.veral"]);
    assert_eq!(run.code, 1);
    let message = message_at(&run.err, "schema_continuation.veral:3:9");
    assert!(message.starts_with("syntax\n"), "{message}");
    assert!(
        message.contains("A line of 8 spaces continues a value, and a schema has no values to continue."),
        "{message}"
    );
}

// ---- the review of the v0.1 pass ----

/// Runs `veral check <a schema file with this text> good.veral`, the schema being in the system temporary folder (a folder named
/// for the test), and returns the run and the path the schema was given by.
fn check_schema(file_name: &str, text: &str) -> (Run, String) {
    let dir = std::env::temp_dir().join(format!("veral-v0-test-{}-{file_name}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a temporary folder");
    let file = dir.join(file_name);
    std::fs::write(&file, text).expect("the file is written");
    let path = file.to_str().expect("the path is text").to_string();
    let run = check_with(&path, &["good.veral"]);
    std::fs::remove_dir_all(&dir).expect("the temporary folder goes");
    (run, path)
}

#[test]
fn a_lexer_fault_is_always_reported_and_a_value_it_cut_off_is_not_called_missing() {
    // the tab ends the lines read; `note` could have had its value on the line the lexer stopped at
    let run = check(&["lexer_in_continuation.veral"]);
    assert_eq!(run.code, 1);
    let message = message_at(&run.err, "lexer_in_continuation.veral:3:9");
    assert!(message.starts_with("syntax\n"), "{message}");
    assert!(message.contains("A tab is not allowed"), "{message}");
    assert!(!run.err.contains("has no value"), "{}", run.err);
    assert!(run.err.ends_with("1 problem in 1 file.\n"), "{}", run.err);
}

#[test]
fn a_parser_fault_and_the_lexer_fault_after_it_are_both_reported() {
    let run = check(&["parser_then_lexer.veral"]);
    assert_eq!(run.code, 1);
    let first = message_at(&run.err, "parser_then_lexer.veral:2:5");
    assert!(first.contains("The field `note` has no value."), "{first}");
    let second = message_at(&run.err, "parser_then_lexer.veral:4:1");
    assert!(second.contains("A tab is not allowed"), "{second}");
    assert!(run.err.ends_with("2 problems in 1 file.\n"), "{}", run.err);
}

#[test]
fn a_field_with_no_value_is_reported_when_the_lexer_stopped_at_a_new_block() {
    // the faulty line starts in column 1 with text, so it could not have continued `note`
    let run = check(&["note_then_tab_header.veral"]);
    assert_eq!(run.code, 1);
    let first = message_at(&run.err, "note_then_tab_header.veral:2:5");
    assert!(first.contains("The field `note` has no value."), "{first}");
    let second = message_at(&run.err, "note_then_tab_header.veral:3:5");
    assert!(second.contains("A tab is not allowed"), "{second}");
}

#[test]
fn the_block_before_a_lexer_stop_at_a_new_block_is_finished_and_the_block_it_stopped_in_is_not() {
    // SPEC.md D0 and section 2.2
    let (finished, _) = check_text("finished_block.veral", "Term t1\n    kind       thng\nTerm\tt2\n");
    assert_eq!(finished.code, 1);
    assert_eq!(
        finished.err.matches("error: missing-field").count(),
        2,
        "word and meaning: {}",
        finished.err
    );
    assert!(
        finished.err.ends_with("4 problems in 1 file.\n"),
        "{}",
        finished.err
    );
    let (unfinished, _) = check_text(
        "unfinished_block.veral",
        "Term t1\n    kind       thng\n\u{2003}Term t2\n",
    );
    assert_eq!(unfinished.code, 1);
    assert!(!unfinished.err.contains("missing-field"), "{}", unfinished.err);
    assert!(
        unfinished.err.contains("error: unknown-value"),
        "{}",
        unfinished.err
    );
    assert!(
        unfinished.err.ends_with("2 problems in 1 file.\n"),
        "{}",
        unfinished.err
    );
}

#[test]
fn a_crlf_file_is_read_as_a_file_with_lf_line_ends() {
    let good = std::fs::read_to_string(format!("{FIXTURES}/good.veral")).expect("good.veral is there");
    let (run, _) = check_text("crlf.veral", &good.replace('\n', "\r\n"));
    assert_eq!(run.code, 0, "stderr: {}", run.err);
    assert_eq!(run.out, GOOD_PASS);
}

#[test]
fn a_lone_cr_is_not_a_line_end_and_is_a_whitespace_fault() {
    let (run, path) = check_text("lone_cr.veral", "Term requirement\r    word       requirement\n");
    assert_eq!(run.code, 1);
    let message = message_at(&run.err, &format!("{path}:1:17"));
    assert!(
        message.contains("The character U+000D is not allowed; only the space separates."),
        "{message}"
    );
}

/// The characters SPEC.md lists as `OtherWs`.
fn other_whitespace() -> Vec<char> {
    [
        0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x85, 0xA0, 0x1680, 0x2028, 0x2029, 0x202F, 0x205F, 0x3000,
    ]
    .into_iter()
    .chain(0x2000..=0x200A)
    .filter_map(char::from_u32)
    .collect()
}

#[test]
fn the_whitespace_characters_of_the_spec_are_exactly_those_unicode_calls_white_space_but_the_space() {
    let unicode: Vec<char> = (0..=0x10_FFFF_u32)
        .filter_map(char::from_u32)
        .filter(|c| c.is_whitespace() && *c != ' ')
        .collect();
    let mut listed = other_whitespace();
    listed.sort_unstable();
    assert_eq!(listed, unicode);
}

#[test]
fn every_whitespace_character_the_spec_lists_is_refused_in_a_line_and_a_neighbour_is_not() {
    for c in other_whitespace().into_iter().filter(|c| *c != '\n') {
        let text = format!("Term requirement\n    word       req{c}uirement\n");
        let (run, path) = check_text("whitespace.veral", &text);
        assert_eq!(run.code, 1, "U+{:04X}", u32::from(c));
        let message = message_at(&run.err, &format!("{path}:2:"));
        assert!(
            message.starts_with("syntax\n"),
            "U+{:04X}: {message}",
            u32::from(c)
        );
    }
    // a zero-width space is not white space: it is an ordinary character of a value
    let (run, _) = check_text(
        "zero_width.veral",
        "Term requirement\n    word       req\u{200b}uirement\n",
    );
    assert!(!run.err.contains("is not allowed"), "{}", run.err);
}

#[test]
fn an_id_that_is_not_valid_is_still_an_instance_so_a_reference_to_it_is_not_unknown_term() {
    // SPEC.md O16 (kept): the id `a.b` is not a valid id (D2), but it is in Ids(Term)
    let text = "Term a.b\n    word       a\n    kind       thing\n    meaning    A placeholder meaning.\n\
                Term c\n    word       c\n    kind       thing\n    meaning    A placeholder meaning.\n    broader    a.b\n";
    let (run, path) = check_text("invalid_id_referenced.veral", text);
    assert_eq!(run.code, 1);
    assert!(run.err.contains(&format!("{path}:1:6")), "{}", run.err);
    assert!(run.err.contains("error: bad-id"), "{}", run.err);
    assert!(!run.err.contains("unknown-term"), "{}", run.err);
    assert!(run.err.ends_with("1 problem in 1 file.\n"), "{}", run.err);
}

#[test]
fn an_unknown_term_in_a_continued_value_is_marked_on_every_line_it_covers() {
    // the same marking as an unknown value, at the other site
    let text = "Term a\n    word       a\n    kind       thing\n    meaning    A placeholder meaning.\n    broader    no\n        pe\n";
    let (run, path) = check_text("continued_term.veral", text);
    assert_eq!(run.code, 1);
    let message = message_at(&run.err, &format!("{path}:5:16"));
    assert!(message.starts_with("unknown-term\n"), "{message}");
    assert!(message.contains("No Term is called `no pe`."), "{message}");
    let marked = format!(
        "  5 |     broader    no\n{}\n  6 |         pe\n{}\n",
        marks(1, 16, 2),
        marks(1, 9, 2)
    );
    assert!(message.contains(&marked), "{message}");
}

#[test]
fn two_enum_or_class_names_alike_and_a_built_in_name_are_syntax_faults() {
    // SPEC.md W1
    let (twice, path) = check_schema(
        "name_twice.veral",
        "class Term\n    id    identifier\n\nclass Term\n    id    identifier\n",
    );
    assert_eq!(twice.code, 1);
    let message = message_at(&twice.err, &format!("{path}:4:7"));
    assert!(message.starts_with("syntax\n"), "{message}");
    assert!(
        message.contains("`Term` is already the name of an enum or class (line 1)."),
        "{message}"
    );
    let (built_in, path) = check_schema("name_built_in.veral", "class text\n    id    identifier\n");
    let message = message_at(&built_in.err, &format!("{path}:1:7"));
    assert!(
        message.contains("`text` is the name of a built-in type."),
        "{message}"
    );
}

#[test]
fn a_field_named_twice_in_a_class_is_a_syntax_fault() {
    // SPEC.md W2
    let text = "class Term\n    id    identifier\n    word  text\n    word  text\n";
    let (run, path) = check_schema("field_twice.veral", text);
    assert_eq!(run.code, 1);
    let message = message_at(&run.err, &format!("{path}:4:5"));
    assert!(message.starts_with("syntax\n"), "{message}");
    assert!(
        message.contains("The class Term has the field `word` twice."),
        "{message}"
    );
}

#[test]
fn each_syntax_sentence_of_the_schema_parser_is_said_at_its_place() {
    // (the schema text, the place, the sentence)
    let cases = [
        (
            "    id    identifier\n",
            "1:5",
            "A field line belongs under a class line.",
        ),
        ("enum 1bad: a | b\n", "1:6", "`1bad` is not a name for an enum."),
        (
            "class Term\n    id?   identifier\n",
            "2:5",
            "The field `id` is exactly one and takes no mark.",
        ),
        (
            "class Term\n    id    identifier\n    size  text /x/\n",
            "3:16",
            "Only the type `identifier` takes a pattern.",
        ),
        (
            "class Term\n    id    identifier\n    size  text junk\n",
            "3:16",
            "Nothing may follow the type of a field.",
        ),
        (
            "class Term\n    id    identifier\n    size?? text\n",
            "3:9",
            "A field has one mark at most.",
        ),
        (
            "rule Requirement if x = y then z not empty\n",
            "1:6",
            "A rule needs a class name and a colon.",
        ),
        (
            "rule 1bad: if a = b then c not empty\n",
            "1:6",
            "`1bad` is not a class name.",
        ),
        (
            "rule R: if a = b then c not empty extra\n",
            "1:35",
            "Nothing may follow `not empty`.",
        ),
        // the `empty` ending: its own sentence, and the token count (a word after `empty` is the eighth, not the ninth)
        (
            "rule R: if a = b then c empty extra\n",
            "1:31",
            "Nothing may follow `empty`.",
        ),
        (
            "rule R: if a = b then c not x\n",
            "1:29",
            "`x` is not what a rule has here.",
        ),
        ("rule R: if a = b then c not\n", "1:28", "The rule ends too soon."),
        (
            "rule R: if a = b then c exists\n",
            "1:25",
            "`exists` is not what a rule has here.",
        ),
    ];
    for (index, (text, place, sentence)) in cases.into_iter().enumerate() {
        let (run, path) = check_schema("sentence.veral", text);
        assert_eq!(run.code, 1, "case {index}: {text}");
        let message = message_at(&run.err, &format!("{path}:{place}"));
        assert!(message.starts_with("syntax\n"), "case {index}: {message}");
        assert!(
            message.contains(sentence),
            "case {index}: want `{sentence}` in {message}"
        );
    }
}

#[test]
fn a_rule_with_the_field_name_left_out_before_not_empty_says_so() {
    // `then not empty` is the field `not` that must be empty (SPEC.md 3.1); if the schema has no field `not`, the likely cause is
    // a forgotten name, and the unknown-field fault says so
    let text = "class T\n    id    identifier\n    x?    text\nrule T: if x = a then not empty\n";
    let (run, path) = check_schema("forgot_field.veral", text);
    assert_eq!(run.code, 1);
    let message = message_at(&run.err, &format!("{path}:4:23"));
    assert!(message.starts_with("unknown-field\n"), "{message}");
    assert!(
        message.contains("The class T has no field called `not`."),
        "{message}"
    );
    assert!(
        message.contains("Did you leave out the field name before `not empty`?"),
        "{message}"
    );
    // a rule that names its field has no such note
    let named = "class T\n    id    identifier\n    x?    text\nrule T: if x = a then y not empty\n";
    let (run, path) = check_schema("named_field.veral", named);
    let message = message_at(&run.err, &format!("{path}:4:23"));
    assert!(!message.contains("leave out the field name"), "{message}");
}

#[test]
fn two_blocks_with_the_same_invalid_id_give_their_bad_id_faults_and_no_repeated_id_fault() {
    // SPEC.md D3 (decided 2026-12-02): one root error, not a chain; the duplicate shows once the id is fixed
    let block = "    word       a\n    kind       thing\n    meaning    A placeholder meaning.\n";
    let (run, path) = check_text(
        "same_invalid_id.veral",
        &format!("Term a.b\n{block}Term a.b\n{block}"),
    );
    assert_eq!(run.code, 1);
    assert_eq!(run.err.matches("error: bad-id").count(), 2, "{}", run.err);
    assert_eq!(
        run.err.matches("is not a valid id for a Term.").count(),
        2,
        "{}",
        run.err
    );
    assert!(
        run.err.contains(&format!("{path}:1:6")) && run.err.contains(&format!("{path}:5:6")),
        "{}",
        run.err
    );
    assert!(!run.err.contains("is already the id"), "{}", run.err);
    assert!(run.err.ends_with("2 problems in 1 file.\n"), "{}", run.err);
}
