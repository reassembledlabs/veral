//! `verify`, layers L1a and L1b: the state of each pair of scenario and root, the hole reasons in their fixed order, orphans and
//! duplicates, the exit codes of both modes, and the verdict file (R-9 to R-13, R-15, R-16, R-18, R-22 to R-31, R-33, R-36, R-44 to R-46,
//! R-53 to R-56, R-68, R-69, R-77, R-78, R-81 to R-86, R-93, R-98, R-118, R-119, R-128, R-133, R-134, R-137, R-140, R-144, R-154).
#![cfg(unix)]
mod common;

use common::project::{Opts, Project, fail_assert, pass, pass_in, skip};
use veral_verify::event::Event;
use veral_verify::hash::h2;
use veral_verify::lock::Lock;
use veral_verify::verify::Verdict;

/// The twelve reasons of the Term `hole-reason`, in their fixed order.
const ORDER: [&str; 12] = [
    "no-file",
    "unaccepted",
    "stub",
    "stale-scenario",
    "stale-requirement",
    "judge-changed",
    "harness-changed",
    "failing",
    "skipped",
    "not-run",
    "undecided",
    "unproven",
];

/// A root of origin `existing`, so that red kind `none` is no hole, with `S-1` accepted as `none` and run green.
fn bound() -> Project {
    let mut project = Project::build(&[("root-a", "existing")]);
    project.accepted_none();
    project
}

fn line(verdict: &Verdict, scenario: &str) -> String {
    Project::pair_line(verdict, scenario, "root-a")
}

fn reasons(verdict: &Verdict, scenario: &str) -> Vec<String> {
    let text = line(verdict, scenario);
    let Some((_, rest)) = text.split_once(" [") else {
        return Vec::new();
    };
    let inside = rest.split_once(']').expect("a closing bracket").0;
    inside.split(", ").map(ToString::to_string).collect()
}

fn verify(project: &Project) -> Verdict {
    project.verify(false).expect("a verdict")
}

fn assert_reasons(project: &Project, expected: &[&str]) {
    let verdict = verify(project);
    assert_eq!(reasons(&verdict, "S-1"), expected, "{}", verdict.print);
    let first = expected.first().expect("a hole has a reason");
    assert!(
        line(&verdict, "S-1").starts_with(&format!("S-1 root-a: hole {first} [")),
        "{}",
        verdict.print
    );
}

#[test]
fn r9_r12_a_scenario_whose_row_and_tests_hold_is_bound_and_a_scenario_that_is_not_is_a_hole() {
    let mut project = Project::build(&[("root-a", "new")]);
    project.accepted_tdd();
    let verdict = verify(&project);
    assert_eq!(line(&verdict, "S-1"), "S-1 root-a: bound", "{}", verdict.print);
    assert_eq!(verdict.code, 0);
    assert!(
        verdict
            .print
            .contains("requirement R-1 (approved): bound 1, hole 0, waived 0; red: tdd 1, demo 0, none 0"),
        "{}",
        verdict.print
    );
    assert!(
        verdict
            .print
            .contains("counts: bound 1, hole 0, waived 0, orphan 0, duplicate 0, draft 0"),
        "{}",
        verdict.print
    );
    project.set_hash("Scenario", "S-1", "h2:scen-1b");
    let verdict = verify(&project);
    assert!(
        line(&verdict, "S-1").starts_with("S-1 root-a: hole "),
        "{}",
        verdict.print
    );
    assert!(verdict.print.contains("bound 0, hole 1"), "{}", verdict.print);
}

#[test]
fn r133_verify_reads_only_the_records_of_the_tree_it_sees_now() {
    let mut project = Project::build(&[("root-a", "new")]);
    project.accepted_tdd();
    let verdict = verify(&project);
    assert!(
        verdict
            .print
            .contains("records root-a: 1 read, 1 of another tree"),
        "{}",
        verdict.print
    );
    assert_eq!(
        line(&verdict, "S-1"),
        "S-1 root-a: bound",
        "the failing red record of the old tree is not read"
    );
    project.write_in_root("src/lib.rs", "// Placeholder line L\n");
    assert_eq!(
        reasons(&verify(&project), "S-1"),
        ["not-run"],
        "no record is of this tree"
    );
}

#[test]
fn r13_r154_the_first_reason_stands_for_the_hole_and_the_list_holds_all_in_the_fixed_order() {
    let mut project = bound();
    project.write_in_root(
        "tests/scenarios/s_1.rs",
        "//! veral: spec-a:S-1\n//! veral-stub: remove this line when the tests are written.\n",
    );
    project.set_hash("Scenario", "S-1", "h2:scen-1b");
    project.set_hash("Requirement", "R-1", "h2:req-1b");
    project.write_in_root("Cargo.toml", "# Placeholder line M\n");
    let verdict = verify(&project);
    let all = reasons(&verdict, "S-1");
    assert_eq!(
        all,
        [
            "stub",
            "stale-scenario",
            "stale-requirement",
            "judge-changed",
            "harness-changed",
            "not-run"
        ],
        "{}",
        verdict.print
    );
    let positions: Vec<usize> = all
        .iter()
        .map(|name| ORDER.iter().position(|each| each == name).expect("known"))
        .collect();
    assert!(
        positions.windows(2).all(|pair| pair[0] < pair[1]),
        "the fixed order: {positions:?}"
    );
    assert!(
        line(&verdict, "S-1").starts_with("S-1 root-a: hole stub ["),
        "the first reason stands for the hole"
    );
    let file = &verdict.file;
    assert!(
        file.contains(r#""reason":"stub","reasons":["stub","stale-scenario","stale-requirement","judge-changed","harness-changed","not-run"]"#),
        "{file}"
    );
}

#[test]
fn r13_r154_a_failing_test_and_a_skipped_test_give_failing_then_skipped_once_each() {
    let mut project = bound();
    std::fs::remove_file(project.record("run-1"))
        .expect("the records of one tree must agree, so the green one goes");
    let (_, result) = project.run_cases(&[fail_assert("root-a", "s_1::then_1"), skip("s_1::then_2")]);
    result.expect("a valid run");
    assert_reasons(&project, &["failing", "skipped"]);
}

#[test]
fn r81_a_scenario_with_no_scenario_file_is_no_file_and_its_lock_row_is_an_orphan() {
    let project = bound();
    std::fs::remove_file(project.path("cfg/root-a/tests/scenarios/s_1.rs")).expect("remove");
    let verdict = verify(&project);
    assert_eq!(reasons(&verdict, "S-1")[0], "no-file", "{}", verdict.print);
    assert!(
        verdict.print.contains("orphan root-a: S-1 lock-row-without-file"),
        "{}",
        verdict.print
    );
    assert_eq!(verdict.code, 1, "an orphan exits 1 in non-strict mode too");
}

#[test]
fn r128_a_real_file_with_no_lock_row_is_unaccepted() {
    let mut project = Project::build(&[("root-a", "existing")]);
    project.green();
    assert_reasons(&project, &["unaccepted"]);
}

#[test]
fn r126_a_lock_row_that_no_acceptance_event_backs_is_unaccepted() {
    let project = bound();
    let lock = project.bind_file("lock");
    assert!(lock.contains("then_2"));
    project.write_bind_file(
        "lock",
        &lock.replace("crate-a::scenarios s_1::then_2", "crate-a::scenarios s_1::then_9"),
    );
    assert_reasons(&project, &["unaccepted", "judge-changed", "not-run"]);
    project.write_bind_file("lock", &lock);
    assert_eq!(line(&verify(&project), "S-1"), "S-1 root-a: bound");
    std::fs::remove_file(project.path("locks/veral.root-a.events")).expect("remove");
    assert_reasons(&project, &["unaccepted"]);
}

#[test]
fn r82_a_scenario_file_that_holds_the_stub_marker_is_a_stub() {
    let mut project = bound();
    project.write_in_root(
        "tests/scenarios/s_1.rs",
        "//! veral: spec-a:S-1\n//! veral-stub: remove this line when the tests are written.\n\n#[test]\nfn then_1() {}\n",
    );
    project.green();
    assert_reasons(&project, &["stub", "judge-changed"]);
}

#[test]
fn r55_a_scenario_whose_pin_differs_from_its_row_is_stale_scenario() {
    let mut project = bound();
    project.set_hash("Scenario", "S-1", "h2:scen-1b");
    assert_reasons(&project, &["stale-scenario"]);
}

#[test]
fn r56_r118_a_changed_requirement_or_a_changed_term_one_hop_away_is_stale_requirement() {
    for change in ["requirement", "uses term", "system term", "added waiver"] {
        let mut project = bound();
        match change {
            "requirement" => project.set_hash("Requirement", "R-1", "h2:req-1b"),
            "uses term" => project.set_hash("Term", "t-b", "h2:t-bb"),
            "system term" => project.set_hash("Term", "t-a", "h2:t-ab"),
            _ => {
                project.add_field("Requirement", "R-1", "waiver", "Placeholder waiver");
                project.set_hash("Requirement", "R-1", "h2:req-1w");
            }
        }
        let verdict = verify(&project);
        assert_eq!(
            reasons(&verdict, "S-1"),
            ["stale-requirement"],
            "{change}: {}",
            verdict.print
        );
    }
    // a Term that no requirement of the scenario uses
    let mut project = bound();
    project.spec_term("t-z");
    project.set_hash("Term", "t-z", "h2:t-zz");
    assert_eq!(line(&verify(&project), "S-1"), "S-1 root-a: bound");
}

#[test]
fn r119_a_changed_why_does_not_flag_the_scenarios_under_it() {
    let mut project = bound();
    let outcome = serde_json::json!({"class": "Outcome", "id": "O-1", "hash": "h2:o-1", "fields": [["why", "Placeholder why"]]});
    project.item("Requirement", "R-1")["fields"]
        .as_array_mut()
        .expect("fields")
        .push(serde_json::json!(["serves", "O-1"]));
    project.add_item(outcome);
    let green = project.green();
    let mut opts = Opts::new(&green);
    opts.approval = Some("card-a");
    project
        .accept_with(&opts)
        .expect("re-accepted with the Outcome in the spec");
    project.set_hash("Outcome", "O-1", "h2:o-1-changed");
    let verdict = verify(&project);
    assert_eq!(line(&verdict, "S-1"), "S-1 root-a: bound", "{}", verdict.print);
}

#[test]
fn r54_a_scenario_file_that_differs_from_its_row_is_judge_changed() {
    let mut project = bound();
    let text = project.read_in_root("tests/scenarios/s_1.rs");
    project.write_in_root(
        "tests/scenarios/s_1.rs",
        &text.replace("assert_eq!(2, 2);", "assert_eq!(2, 2 + 0);"),
    );
    project.green();
    assert_reasons(&project, &["judge-changed"]);
}

#[test]
fn r11_a_test_id_under_the_segment_that_the_row_does_not_hold_is_judge_changed() {
    let mut project = bound();
    let (_, result) = project.run_cases(&[pass("s_1::then_1"), pass("s_1::then_2"), pass("s_1::then_3")]);
    result.expect("a valid run");
    assert_reasons(&project, &["judge-changed"]);
}

#[test]
fn r10_r18_a_recorded_test_id_that_did_not_run_is_not_run() {
    let mut project = bound();
    let (_, result) = project.run_cases(&[pass("s_1::then_1")]);
    result.expect("a valid run");
    assert_reasons(&project, &["not-run"]);
}

#[test]
fn r45_a_claimed_test_that_the_result_file_leaves_out_is_a_hole_and_never_silence() {
    // nextest 0.9.152 leaves an `#[ignore]`d test out of its JUnit file, with no `skipped` element (FORMATS section 8)
    let mut project = bound();
    let (_, result) = project.run_cases(&[pass("s_1::then_1"), pass("module::unit")]);
    result.expect("a valid run");
    let verdict = verify(&project);
    assert_eq!(reasons(&verdict, "S-1"), ["not-run"], "{}", verdict.print);
    assert_eq!(verdict.code, 0, "non-strict: counted, not failed");
    assert_eq!(
        project.verify(true).expect("verdict").code,
        1,
        "strict: a hole exits 1"
    );
}

#[test]
fn r83_a_failing_claimed_test_is_a_hole() {
    let mut project = bound();
    std::fs::remove_file(project.record("run-1"))
        .expect("the records of one tree must agree, so the green one goes");
    let (_, result) = project.run_cases(&[fail_assert("root-a", "s_1::then_1"), pass("s_1::then_2")]);
    result.expect("a valid run");
    assert_reasons(&project, &["failing"]);
}

#[test]
fn r16_r84_a_skipped_claimed_test_is_a_hole_and_never_a_pass() {
    let mut project = bound();
    std::fs::remove_file(project.record("run-1"))
        .expect("the records of one tree must agree, so the green one goes");
    let (_, result) = project.run_cases(&[pass("s_1::then_1"), skip("s_1::then_2")]);
    result.expect("a valid run");
    assert_reasons(&project, &["skipped"]);
    let verdict = verify(&project);
    assert!(!line(&verdict, "S-1").contains("bound"), "{}", verdict.print);
}

#[test]
fn r98_a_parameterised_test_is_passed_only_when_all_its_cases_pass() {
    let mut project = Project::build_with(&[("root-a", "existing")], "lines");
    let cases = |second: String| vec![pass("s_1::then_1::case_1"), second];
    let (green, result) = project.run_cases(&cases(pass("s_1::then_1::case_2")));
    result.expect("a valid run");
    project.accept_with(&Opts::new(&green)).expect("accepted");
    assert_eq!(line(&verify(&project), "S-1"), "S-1 root-a: bound");
    // the records of one tree must agree (R-134), so the earlier record is taken away before each of the next runs
    std::fs::remove_file(project.record(&green)).expect("remove");
    let (failing, result) = project.run_cases(&cases(fail_assert("root-a", "s_1::then_1::case_2")));
    result.expect("a valid run");
    assert_reasons(&project, &["failing"]);
    std::fs::remove_file(project.record(&failing)).expect("remove");
    let (_, result) = project.run_cases(&[pass("s_1::then_1::case_1")]);
    result.expect("a valid run");
    let verdict = verify(&project);
    assert!(
        reasons(&verdict, "S-1").contains(&"not-run".to_string()),
        "a parameterised test with a case that did not run is not-run: {}",
        verdict.print
    );
}

#[test]
fn r134_records_of_one_tree_that_disagree_on_a_claimed_test_make_it_undecided() {
    let mut project = bound();
    let (_, result) = project.run_cases(&[fail_assert("root-a", "s_1::then_1"), pass("s_1::then_2")]);
    result.expect("a valid run");
    // the green record of the accept and this one are of the same tree, and disagree on then_1
    let verdict = verify(&project);
    assert_eq!(reasons(&verdict, "S-1"), ["undecided"], "{}", verdict.print);
}

#[test]
fn r53_r140_a_changed_harness_or_a_changed_config_item_is_harness_changed() {
    let mut project = bound();
    project.write_in_root("Cargo.toml", "# Placeholder line N\n");
    project.green();
    assert_reasons(&project, &["harness-changed"]);

    let project = bound();
    let config = std::fs::read_to_string(project.config()).expect("config");
    std::fs::write(
        project.config(),
        config.replace(
            "    ignore     root-a/target\n",
            "    ignore     root-a/target\n    ignore     root-a/other\n",
        ),
    )
    .expect("write");
    assert_reasons(&project, &["harness-changed"]);

    let project = bound();
    let config = std::fs::read_to_string(project.config()).expect("config");
    std::fs::write(
        project.config(),
        config.replace("stubs      ids", "stubs      lines"),
    )
    .expect("write");
    assert_reasons(&project, &["harness-changed"]);
}

#[test]
fn r68_r69_r95_a_new_root_needs_red_and_an_existing_root_counts_the_back_filled_tests() {
    let mut fresh = Project::build(&[("root-a", "new")]);
    fresh.accepted_none();
    let verdict = verify(&fresh);
    assert_eq!(reasons(&verdict, "S-1"), ["unproven"], "{}", verdict.print);
    assert_eq!(
        fresh.verify(false).expect("verdict").file,
        fresh.verify(true).expect("verdict").file,
        "both modes"
    );
    assert_eq!(fresh.verify(true).expect("verdict").code, 1);
    let existing = bound();
    let verdict = verify(&existing);
    assert_eq!(line(&verdict, "S-1"), "S-1 root-a: bound");
    assert!(
        verdict.print.contains("red: tdd 0, demo 0, none 1"),
        "{}",
        verdict.print
    );
}

#[test]
fn r15_a_scenario_of_a_draft_requirement_is_reported_and_never_counted_in_the_exit_code() {
    let mut project = bound();
    project.set_status("R-1", "draft");
    project.set_hash("Scenario", "S-1", "h2:scen-1b");
    let verdict = project.verify(true).expect("verdict");
    assert!(
        line(&verdict, "S-1").ends_with("(draft: not counted)"),
        "{}",
        verdict.print
    );
    assert_eq!(verdict.code, 0, "strict mode does not count it");
    assert!(
        verdict.print.contains("hole 0") && verdict.print.contains("draft 1"),
        "{}",
        verdict.print
    );
}

#[test]
fn r22_r23_a_waiver_that_the_row_holds_is_waived_and_a_waiver_added_later_is_stale_requirement() {
    let mut project = Project::build(&[("root-a", "existing")]);
    project.add_field("Requirement", "R-1", "waiver", "Placeholder waiver");
    project.set_hash("Requirement", "R-1", "h2:req-1w");
    accepted_with_card(&mut project);
    let verdict = project.verify(true).expect("verdict");
    assert_eq!(line(&verdict, "S-1"), "S-1 root-a: waived", "{}", verdict.print);
    assert_eq!(verdict.code, 0);
    assert!(
        verdict.print.contains("waived 1") && verdict.print.contains("bound 0"),
        "{}",
        verdict.print
    );

    let mut late = bound();
    late.add_field("Requirement", "R-1", "waiver", "Placeholder waiver");
    late.set_hash("Requirement", "R-1", "h2:req-1w");
    assert_reasons(&late, &["stale-requirement"]);
    assert_eq!(late.verify(true).expect("verdict").code, 1);
}

#[test]
fn r22_r23_a_scenario_is_waived_only_when_every_approved_requirement_it_verifies_is_waived() {
    let mut project = Project::build(&[("root-a", "existing")]);
    project.add_item(serde_json::json!({
        "class": "Requirement", "id": "R-2", "hash": "h2:req-2", "fields": [["status", "approved"]]
    }));
    project.add_field("Scenario", "S-1", "verifies", "R-2");
    project.add_field("Requirement", "R-1", "waiver", "Placeholder waiver");
    project.set_hash("Requirement", "R-1", "h2:req-1w");
    accepted_with_card(&mut project);
    let verdict = project.verify(true).expect("verdict");
    assert_eq!(line(&verdict, "S-1"), "S-1 root-a: bound", "{}", verdict.print);
}

/// `S-1` accepted as `none` with the approval reference that a waiver needs at its first accept (R-60).
fn accepted_with_card(project: &mut Project) {
    let green = project.green();
    let mut opts = Opts::new(&green);
    opts.approval = Some("card-a");
    project.accept_with(&opts).expect("accepted with a card");
}

#[test]
fn r24_two_scenario_files_that_claim_one_scenario_are_a_duplicate() {
    let project = bound();
    project.write_in_root("tests/scenarios/s_1_copy.rs", &Project::scenario_text("S-1"));
    let verdict = verify(&project);
    assert!(
        verdict.print.contains("duplicate root-a: S-1 two-files"),
        "{}",
        verdict.print
    );
    assert_eq!(verdict.code, 1, "a duplicate exits 1 in non-strict mode");
}

#[test]
fn r25_one_test_id_that_appears_twice_is_a_duplicate() {
    let mut project = bound();
    let (_, result) = project.run_cases(&[pass("s_1::then_1"), pass("s_1::then_1"), pass("s_1::then_2")]);
    result.expect("a valid run");
    let verdict = verify(&project);
    assert!(
        verdict
            .print
            .contains("duplicate root-a: crate-a::scenarios s_1::then_1 test-id-twice"),
        "{}",
        verdict.print
    );
    assert_eq!(verdict.code, 1);
}

#[test]
fn r3_r85_a_header_that_disagrees_with_its_path_or_names_an_unknown_scenario_is_an_orphan() {
    let project = bound();
    project.write_in_root("tests/scenarios/s_7.rs", "//! veral: spec-a:S-1\n");
    let verdict = verify(&project);
    assert!(
        verdict.print.contains("orphan root-a: s_7 header-mismatch")
            || verdict.print.contains("duplicate root-a: S-1"),
        "{}",
        verdict.print
    );
    std::fs::remove_file(project.path("cfg/root-a/tests/scenarios/s_7.rs")).expect("remove");
    project.write_in_root("tests/scenarios/s_9.rs", "//! veral: spec-a:S-9\n");
    let verdict = verify(&project);
    assert!(
        verdict.print.contains("orphan root-a: s_9 unknown-scenario"),
        "{}",
        verdict.print
    );
    assert_eq!(verdict.code, 1);
    std::fs::remove_file(project.path("cfg/root-a/tests/scenarios/s_9.rs")).expect("remove");
    project.write_in_root("tests/scenarios/notes.rs", "// Placeholder line P\n");
    assert_eq!(
        verify(&project).code,
        0,
        "a file with no header claims nothing and is no orphan"
    );
}

#[test]
fn r3_r85_a_header_that_names_another_spec_is_a_header_mismatch_orphan_and_never_a_claim() {
    let project = bound();
    project.write_in_root("tests/scenarios/s_8.rs", "//! veral: spec-b:S-1\n");
    let verdict = verify(&project);
    assert!(
        verdict.print.contains("orphan root-a: s_8 header-mismatch"),
        "{}",
        verdict.print
    );
    assert!(!verdict.print.contains("duplicate root-a"), "{}", verdict.print);
    assert_eq!(verdict.code, 1);
}

#[test]
fn r4_a_segment_of_a_scenario_with_no_scenario_file_is_an_orphan() {
    let mut project = bound();
    project.add_scenario("S-2", 1);
    std::fs::remove_file(project.path("cfg/root-a/tests/scenarios/s_2.rs")).expect("remove");
    let (_, result) = project.run_cases(&[
        pass("s_1::then_1"),
        pass("s_1::then_2"),
        pass_in("crate-a::other", "s_2::then_1"),
    ]);
    result.expect("a valid run");
    let verdict = verify(&project);
    assert!(
        verdict.print.contains("orphan root-a: s_2 stray-segment"),
        "{}",
        verdict.print
    );
    assert_eq!(verdict.code, 1);
}

#[test]
fn r27_r28_r29_r77_the_exit_codes_of_strict_and_non_strict_mode() {
    let clean = bound();
    assert_eq!(
        (
            clean.verify(false).expect("v").code,
            clean.verify(true).expect("v").code
        ),
        (0, 0)
    );
    let mut holed = bound();
    holed.set_hash("Scenario", "S-1", "h2:scen-1b");
    let (loose, strict) = (holed.verify(false).expect("v"), holed.verify(true).expect("v"));
    assert_eq!(
        (loose.code, strict.code),
        (0, 1),
        "a hole: non-strict 0, strict 1"
    );
    assert!(
        loose.print.contains("counts: bound 0, hole 1"),
        "non-strict prints the counts: {}",
        loose.print
    );
    assert!(loose.print.contains("mode: non-strict") && strict.print.contains("mode: strict"));
    let orphaned = bound();
    orphaned.write_in_root("tests/scenarios/s_9.rs", "//! veral: spec-a:S-9\n");
    assert_eq!(
        (
            orphaned.verify(false).expect("v").code,
            orphaned.verify(true).expect("v").code
        ),
        (1, 1)
    );
}

#[test]
fn r26_the_verdict_file_is_the_same_in_both_modes() {
    let mut project = bound();
    project.set_hash("Scenario", "S-1", "h2:scen-1b");
    let (loose, strict) = (
        project.verify(false).expect("v"),
        project.verify(true).expect("v"),
    );
    assert_eq!(loose.file, strict.file);
    assert_ne!(loose.print, strict.print, "only the printed text names the mode");
}

#[test]
fn r30_r78_r44_r93_an_invalid_run_is_exit_2_in_both_modes_whatever_else_is_found() {
    let mut project = bound();
    project.set_hash("Scenario", "S-1", "h2:scen-1b");
    project.write_in_root("tests/scenarios/s_9.rs", "//! veral: spec-a:S-9\n");
    let fingerprint = project.fingerprint();
    let ids = [
        ("crate-a::scenarios s_1::then_1", "pass"),
        ("crate-a::scenarios s_1::then_2", "pass"),
    ];
    project.forge_record("job-quiet", &fingerprint, 7, &ids);
    for strict in [false, true] {
        let message = project.verify(strict).expect_err("invalid").message().to_string();
        assert!(
            message.starts_with("invalid run:") && message.contains("exited with code 7"),
            "{message}"
        );
    }
    std::fs::remove_file(project.path("records/run.root-a.job-quiet.json")).expect("remove");
    project.forge_record(
        "job-empty",
        &fingerprint,
        0,
        &[("crate-a::scenarios module::unit", "pass")],
    );
    assert!(
        project
            .verify(true)
            .expect_err("invalid")
            .message()
            .contains("no claimed test")
    );
    std::fs::remove_file(project.path("records/run.root-a.job-empty.json")).expect("remove");
    // a record of another tree is not judged
    project.forge_record("job-old", "h2:another-tree", 7, &ids);
    assert!(project.verify(false).is_ok());
}

#[test]
fn r31_a_spec_with_no_requirement_is_exit_2() {
    let project = bound();
    let mut value: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(project.spec_json()).expect("spec")).expect("json");
    let items = value["items"].as_array().expect("items").clone();
    let without = |class: &str| -> serde_json::Value {
        serde_json::json!(
            items
                .iter()
                .filter(|item| item["class"] != class)
                .collect::<Vec<_>>()
        )
    };
    let refusal = |project: &Project| {
        project
            .verify(false)
            .expect_err("nothing to check")
            .message()
            .to_string()
    };
    // no item at all, and no Requirement among the items: the same refusal, the one that names the missing class
    for left in [serde_json::json!([]), without("Requirement")] {
        value["items"] = left;
        project.scratch.write("spec.json", &value.to_string());
        assert_eq!(refusal(&project), "spec.json: it lacks the class `Requirement`");
    }
    // a Requirement with no Scenario is refused for the other class, so the refusal above is not a refusal of any item
    value["items"] = without("Scenario");
    project.scratch.write("spec.json", &value.to_string());
    assert_eq!(refusal(&project), "spec.json: it lacks the class `Scenario`");
}

#[test]
fn r33_r36_there_is_one_line_for_each_requirement_and_for_each_pair_of_scenario_and_root() {
    let mut project = Project::build(&[("root-a", "existing"), ("root-b", "existing")]);
    project.add_scenario("S-2", 2);
    project.at("root-b");
    project.add_scenario_files("S-2");
    let verdict = project.verify(false).expect("a verdict");
    let kinds = |kind: &str| {
        verdict
            .file
            .lines()
            .filter(|line| line.contains(&format!("\"kind\":\"{kind}\"")))
            .count()
    };
    assert_eq!(
        (kinds("requirement"), kinds("pair"), kinds("counts")),
        (1, 4, 1),
        "{}",
        verdict.file
    );
    for pair in ["S-1 root-a", "S-2 root-a", "S-1 root-b", "S-2 root-b"] {
        assert!(
            verdict.print.contains(&format!("{pair}: ")),
            "{pair}\n{}",
            verdict.print
        );
    }
    assert!(
        verdict.print.contains("red: tdd 0, demo 0, none 0"),
        "{}",
        verdict.print
    );
}

#[test]
fn r144_r137_the_verdict_file_holds_only_ids_hashes_state_names_and_counts_and_the_ignore_list_is_printed() {
    let mut project = bound();
    project.set_hash("Scenario", "S-1", "h2:scen-1b");
    project.write_in_root("tests/scenarios/s_9.rs", "//! veral: spec-a:S-9\n");
    let verdict = verify(&project);
    for text in verdict.file.lines() {
        let value: serde_json::Value = serde_json::from_str(text).expect("a JSON line");
        let mut stack = vec![&value];
        while let Some(each) = stack.pop() {
            match each {
                serde_json::Value::Object(map) => stack.extend(map.values()),
                serde_json::Value::Array(list) => stack.extend(list),
                serde_json::Value::String(word) => assert!(
                    word.chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':')),
                    "`{word}` is no id, hash or state name: {text}"
                ),
                _ => {}
            }
        }
    }
    assert!(
        verdict
            .print
            .contains("ignore root-a: root-a/target, root-a/target/out/junit.xml, "),
        "{}",
        verdict.print
    );
    assert!(
        !verdict.file.contains("ignore"),
        "the ignore list is never in the file"
    );
    assert!(
        verdict
            .print
            .contains("one clean run does not show a test to be stable"),
        "{}",
        verdict.print
    );
}

#[test]
fn r45_r2_unclaimed_failures_are_listed_and_a_plain_test_is_only_counted() {
    let mut project = bound();
    let unit =
        r#"<testcase name="module::unit" classname="crate-a::scenarios"><failure type="x"/></testcase>"#
            .to_string();
    let (_, result) = project.run_cases(&[
        pass("s_1::then_1"),
        pass("s_1::then_2"),
        unit,
        pass("module::other"),
    ]);
    result.expect("a valid run: unclaimed failures alone are no reason");
    let verdict = verify(&project);
    assert_eq!(line(&verdict, "S-1"), "S-1 root-a: bound", "{}", verdict.print);
    assert!(
        verdict
            .print
            .contains("unclaimed failures root-a: crate-a::scenarios module::unit"),
        "{}",
        verdict.print
    );
    assert!(
        verdict.print.contains("tests root-a: 2 claimed, 2 plain"),
        "{}",
        verdict.print
    );
}

#[test]
fn r46_verify_reads_run_records_and_never_a_result_file() {
    let project = bound();
    project.write_in_root(
        "target/out/junit.xml",
        &format!(
            "<testsuites>{}</testsuites>",
            fail_assert("root-a", "s_1::then_1")
        ),
    );
    assert_eq!(line(&verify(&project), "S-1"), "S-1 root-a: bound");
}

#[test]
fn r9_r12_a_lock_row_with_no_test_id_is_not_backed_even_when_its_event_says_the_same() {
    let mut project = Project::build(&[("root-a", "existing")]);
    let green = project.accepted_none();
    std::fs::remove_file(project.record(&green)).expect("no record is left to name an extra test");
    // a row and an event written by hand, which agree about an empty set of test ids
    let mut event = Event::read_all(&project.bind_file("events"))
        .expect("events")
        .remove(0);
    event.inputs.insert("test_ids".to_string(), h2(b"[]"));
    project.write_bind_file("events", &format!("{}\n", event.to_line().expect("line")));
    let lock = Lock::read(&project.bind_file("lock")).expect("lock");
    let mut row = lock.row("S-1").expect("row").clone();
    row.test_ids.clear();
    project.write_bind_file("lock", &lock.with_row(row).to_text());
    let verdict = verify(&project);
    assert!(
        line(&verdict, "S-1").starts_with("S-1 root-a: hole unaccepted"),
        "{}",
        verdict.print
    );
}

#[test]
fn r46_a_record_file_whose_name_does_not_match_its_run_id_is_named_in_the_print() {
    let mut project = Project::build(&[("root-a", "existing")]);
    let green = project.accepted_none();
    std::fs::copy(
        project.record(&green),
        project.path("records/run.root-a.misnamed.json"),
    )
    .expect("a copy under another name");
    let verdict = verify(&project);
    assert!(
        verdict.print.contains(
            "records root-a: not read, its name does not match its run id: run.root-a.misnamed.json"
        ),
        "{}",
        verdict.print
    );
    assert!(
        verdict
            .print
            .contains("records root-a: 1 read, 0 of another tree"),
        "the misnamed file is not counted as read: {}",
        verdict.print
    );
    assert_eq!(line(&verdict, "S-1"), "S-1 root-a: bound");
}

#[test]
fn r140_r133_a_failing_root_beside_a_passing_root_stays_a_hole_in_its_own_root() {
    let mut project = Project::build(&[("root-a", "existing"), ("root-b", "existing")]);
    project.at("root-a");
    project.accepted_none();
    project.at("root-b");
    let accepted = project.accepted_none();
    std::fs::remove_file(project.record(&accepted)).expect("the records of one tree must agree");
    let (_, result) = project.run_cases(&[fail_assert("root-b", "s_1::then_1"), pass("s_1::then_2")]);
    result.expect("a valid run");
    let verdict = project.verify(false).expect("verdict");
    assert_eq!(
        Project::pair_line(&verdict, "S-1", "root-a"),
        "S-1 root-a: bound",
        "{}",
        verdict.print
    );
    assert!(
        Project::pair_line(&verdict, "S-1", "root-b").starts_with("S-1 root-b: hole"),
        "{}",
        verdict.print
    );
    assert_eq!(project.verify(true).expect("verdict").code, 1);
}
