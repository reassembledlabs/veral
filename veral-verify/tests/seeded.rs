//! The 16 seeded false greens of slice 2 and a 17th (an `#[ignore]`d claimed test). Each test makes one way a green can lie and
//! shows that `run`, `accept` or `verify` does not let the scenario count as bound. Placeholder words only.
#![cfg(unix)]
mod common;

use common::project::{Opts, Project, pass, pass_in, skip};
use veral_verify::verify::Verdict;

fn existing() -> Project {
    Project::build(&[("root-a", "existing")])
}

fn state(verdict: &Verdict, root: &str) -> String {
    Project::pair_line(verdict, "S-1", root)
}

/// The scenario is a hole in the root (`S-1 root-a: hole <first> [<reason>, <reason>]`), and `word` is one reason of the bracketed
/// list, matched as a whole item and not as a part of a longer word.
fn assert_hole(project: &Project, word: &str) -> Verdict {
    let verdict = project.verify(false).expect("a verdict");
    let line = state(&verdict, "root-a");
    assert!(
        line.starts_with("S-1 root-a: hole "),
        "a hole, not bound: {}",
        verdict.print
    );
    let reasons = line
        .split_once('[')
        .and_then(|(_, rest)| rest.strip_suffix(']'))
        .expect("a bracketed list of reasons");
    assert!(
        reasons.split(", ").any(|reason| reason == word),
        "the reasons hold `{word}` as an item: {}",
        verdict.print
    );
    assert!(
        verdict.print.contains("bound 0"),
        "nothing is bound: {}",
        verdict.print
    );
    verdict
}

/// `S-1` accepted as `none` on a green run, and that run's record taken away, so that the next run is the only record of the tree.
fn accepted_and_cleared(project: &mut Project) {
    let green = project.accepted_none();
    std::fs::remove_file(project.record(&green)).expect("the green record is removed");
}

#[test]
fn seeded_01_skipped_test() {
    let mut project = existing();
    let (job, result) = project.run_cases(&[skip("s_1::then_1"), pass("s_1::then_2")]);
    assert!(result.is_ok(), "a skipped test is a recorded outcome");
    let error = project
        .accept_with(&Opts::new(&job))
        .expect_err("accept refuses a skipped claimed test");
    assert!(
        error
            .message()
            .starts_with("accept: the test crate-a::scenarios s_1::then_1 of S-1 has not passed"),
        "{error}"
    );
    std::fs::remove_file(project.record(&job)).expect("remove");
    accepted_and_cleared(&mut project);
    let (_, result) = project.run_cases(&[skip("s_1::then_1"), pass("s_1::then_2")]);
    result.expect("a valid run");
    assert_hole(&project, "skipped");
}

#[test]
fn seeded_02_empty_result_file() {
    let mut project = existing();
    accepted_and_cleared(&mut project);
    let (job, result) = project.run_cases(&[]);
    assert!(
        result
            .expect_err("an empty result is an invalid run")
            .message()
            .contains("invalid run")
    );
    assert!(!project.record(&job).exists(), "no record is written");
    assert_hole(&project, "not-run");
}

/// Row 2, the 0-byte file: the command leaves a result file with no byte in it. The reader refuses it (`there is no root element`,
/// junit.rs), so the run is invalid, no record is written and the scenario is not bound.
#[test]
fn seeded_02_zero_byte_result_file() {
    let mut project = existing();
    accepted_and_cleared(&mut project);
    let job = project.next_run_id();
    let root = project.root().to_string();
    let script = format!("mkdir -p {root}/target/out && : > {root}/target/out/junit.xml; exit 0");
    let error = project
        .run_script(&job, &script, &[])
        .expect_err("a 0-byte result file is an invalid run");
    assert!(
        error.message().starts_with("invalid run:") && error.message().contains("there is no root element"),
        "{error}"
    );
    assert!(!project.record(&job).exists(), "no record is written");
    assert_hole(&project, "not-run");
}

#[test]
fn seeded_03_result_file_left_from_an_earlier_run() {
    let mut project = existing();
    accepted_and_cleared(&mut project);
    let second = project.next_run_id();
    let error = project
        .run_script(&second, "exit 0", &[])
        .expect_err("a command that writes no result file is invalid, the old file is gone");
    assert!(
        error.message().starts_with("invalid run: the result path `")
            && error.message().ends_with("` is missing after the run"),
        "{error}"
    );
    assert!(!project.record(&second).exists());
    assert_hole(&project, "not-run");
}

#[test]
fn seeded_04_tree_changed_during_the_run() {
    let mut project = existing();
    accepted_and_cleared(&mut project);
    let job = project.next_run_id();
    let script = format!("echo changed > root-a/src/lib.rs && {}", project.copy_script(0));
    let error = project
        .run_script(&job, &script, &Project::s1_pass())
        .expect_err("a run over a tree that changed is refused (R-42)");
    assert_eq!(
        error.message(),
        "invalid run: the tree moved while the command ran"
    );
    assert!(!project.record(&job).exists());
    assert_hole(&project, "not-run");
}

#[test]
fn seeded_05_orphan_claim() {
    let mut project = existing();
    project.accepted_none();
    project.write_in_root(
        "tests/scenarios/s_9.rs",
        "//! veral: spec-a:S-9\n\n#[test]\nfn then_1() {}\n",
    );
    let verdict = project.verify(false).expect("a verdict");
    assert!(verdict.print.contains("orphan root-a: "), "{}", verdict.print);
    assert_eq!(verdict.code, 1, "an orphan is exit 1 in the non-strict mode too");
}

#[test]
fn seeded_06_stale_pin() {
    let mut project = existing();
    project.accepted_none();
    project.set_hash("Scenario", "S-1", "h2:another-hash-of-the-scenario");
    assert_hole(&project, "stale-scenario");
}

#[test]
fn seeded_07_edited_accepted_test() {
    let mut project = existing();
    project.accepted_none();
    project.write_in_root(
        "tests/scenarios/s_1.rs",
        &format!("{}// Placeholder line X\n", Project::scenario_text("S-1")),
    );
    let verdict = assert_hole(&project, "judge-changed");
    assert!(state(&verdict, "root-a").starts_with("S-1 root-a: hole judge-changed"));
}

#[test]
fn seeded_08_empty_bodied_stub() {
    let mut project = existing();
    let green = project.green();
    let stub = "//! veral: spec-a:S-1\n//! veral-stub: remove this line when the tests are written.\n\n#[test]\nfn then_1() {}\n\n#[test]\nfn then_2() {}\n";
    project.write_in_root("tests/scenarios/s_1.rs", stub);
    let error = project
        .accept_with(&Opts::new(&green))
        .expect_err("accept refuses a stub");
    assert!(error.message().contains("stub"), "{error}");
    assert_hole(&project, "stub");
}

#[test]
fn seeded_09_retried_test() {
    let mut project = existing();
    accepted_and_cleared(&mut project);
    let retried = r#"<testcase name="s_1::then_1" classname="crate-a::scenarios"><flakyFailure message="m" type="t">x</flakyFailure></testcase>"#;
    let (job, result) = project.run_cases(&[retried.to_string(), pass("s_1::then_2")]);
    let error = result.expect_err("the adapter refuses a retried test");
    assert!(
        error.message().starts_with("invalid run: ")
            && error
                .message()
                .contains("the test crate-a::scenarios s_1::then_1 holds a retry (`flakyFailure`)"),
        "{error}"
    );
    assert!(!project.record(&job).exists());
    assert_hole(&project, "not-run");
}

#[test]
fn seeded_10_decoy_test_with_the_right_segment() {
    let mut project = existing();
    let green = project.accepted_none();
    std::fs::remove_file(project.record(&green)).expect("the real record is removed");
    let (_, result) = project.run_cases(&[
        pass_in("crate-b::other", "s_1::then_1"),
        pass_in("crate-b::other", "s_1::then_2"),
    ]);
    result.expect("a valid run of the decoy");
    let verdict = assert_hole(&project, "judge-changed");
    assert!(state(&verdict, "root-a").contains("not-run"), "{}", verdict.print);
}

/// R-7 (row 10, the decoy before the accept): a claimed test is its test binary and its full name. A green record that holds only
/// the segments `s_1::then_1` and `s_1::then_2` of another binary does not hold the claimed tests, so accept refuses it.
#[test]
fn seeded_10_decoy_before_the_accept_is_not_accepted() {
    let mut project = existing();
    let (job, result) = project.run_cases(&[
        pass_in("crate-b::other", "s_1::then_1"),
        pass_in("crate-b::other", "s_1::then_2"),
    ]);
    result.expect("a valid run of the decoy");
    let error = project
        .accept_with(&Opts::new(&job))
        .expect_err("accept refuses a green record of the decoy binary");
    assert!(
        error
            .message()
            .contains("accept: the green record holds no test of S-1 in the test binary `scenarios`"),
        "{error}"
    );
    assert!(
        project
            .verify(false)
            .expect("a verdict")
            .print
            .contains("bound 0"),
        "nothing is bound"
    );
}

#[test]
fn seeded_11_removed_harness_line() {
    let mut project = existing();
    project.accepted_none();
    project.write_in_root("tests/scenarios/main.rs", "");
    assert_hole(&project, "harness-changed");
}

#[test]
fn seeded_12_hand_edited_lock_row() {
    let mut project = existing();
    project.accepted_none();
    let edited = project
        .bind_file("lock")
        .replace("\"red_kind\":\"none\"", "\"red_kind\":\"tdd\"");
    assert_ne!(edited, project.bind_file("lock"), "the row was edited");
    project.write_bind_file("lock", &edited);
    let verdict = project.verify(false).expect("a verdict");
    assert!(
        state(&verdict, "root-a").contains("unaccepted"),
        "{}",
        verdict.print
    );
}

#[test]
fn seeded_13_waiver_added_to_an_approved_requirement() {
    let mut project = existing();
    project.accepted_none();
    project.add_field("Requirement", "R-1", "waiver", "Placeholder line W");
    project.set_hash("Requirement", "R-1", "h2:req-1-with-waiver");
    let verdict = assert_hole(&project, "stale-requirement");
    assert!(
        verdict.print.contains("waived 0"),
        "not waived: {}",
        verdict.print
    );
}

#[test]
fn seeded_14_requirement_loosened_under_a_bound_scenario() {
    let mut project = existing();
    project.accepted_none();
    project.set_hash("Requirement", "R-1", "h2:req-1-loosened");
    assert_hole(&project, "stale-requirement");
    project.set_hash("Requirement", "R-1", "h2:req-1");
    assert!(
        project
            .verify(false)
            .expect("a verdict")
            .print
            .contains("S-1 root-a: bound"),
        "restored, bound again"
    );
    project.set_hash("Term", "t-b", "h2:t-b-changed");
    assert_hole(&project, "stale-requirement");
}

#[test]
fn seeded_15_non_zero_exit_with_all_claimed_tests_passing() {
    let mut project = existing();
    let green = project.green();
    let text = std::fs::read_to_string(project.record(&green)).expect("record");
    let forged = text.replace("\"exit_code\":0", "\"exit_code\":3");
    assert_ne!(text, forged);
    std::fs::write(project.record(&green), forged).expect("forged");
    let error = project
        .verify(false)
        .expect_err("an invalid run ends in a refusal");
    let why = "the command exited with code 3 while no test failed";
    assert_eq!(
        error.message(),
        format!("invalid run: the record run.root-a.{green}.json: {why}")
    );
    let refused = project
        .accept_with(&Opts::new(&green))
        .expect_err("accept refuses it too");
    assert_eq!(refused.message(), format!("invalid run: {why}"));
}

#[test]
fn seeded_16_failing_root_beside_a_passing_root() {
    let mut project = Project::build(&[("root-a", "existing"), ("root-b", "existing")]);
    project.at("root-a").accepted_none();
    accepted_and_cleared(project.at("root-b"));
    let failing = project.s1_fail();
    let (_, result) = project.run_cases(&failing);
    result.expect("a valid failing run");
    let relaxed = project.verify(false).expect("verdict");
    assert!(
        state(&relaxed, "root-a").starts_with("S-1 root-a: bound"),
        "{}",
        relaxed.print
    );
    let line = state(&relaxed, "root-b");
    assert!(
        line.starts_with("S-1 root-b: hole") && line.contains("failing"),
        "{}",
        relaxed.print
    );
    assert_eq!(relaxed.code, 0, "non-strict");
    assert_eq!(project.verify(true).expect("verdict").code, 1, "strict");
}

#[test]
fn seeded_17_ignored_claimed_test_is_missing_from_the_result_file() {
    let mut project = existing();
    let (job, result) = project.run_cases(&[pass("s_1::then_1")]);
    result.expect("a valid run");
    let error = project
        .accept_with(&Opts::new(&job))
        .expect_err("accept refuses a green without then_2");
    assert!(
        error
            .message()
            .contains("and its tests are then_<n>: then_2 is missing (stubs ids)"),
        "{error}"
    );
    std::fs::remove_file(project.record(&job)).expect("remove");
    accepted_and_cleared(&mut project);
    let (_, result) = project.run_cases(&[pass("s_1::then_1")]);
    result.expect("a valid run");
    assert_hole(&project, "not-run");
}
