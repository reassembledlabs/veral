//! The reading of a red run (R-64, R-125). The worktree that an accept makes of the red commit is tested through the program and
//! through `accept` (`cli_d.rs`, `gate_accept.rs`).
mod common;

use veral_verify::adapter::adapter_for;
use veral_verify::closed::{FailureKind, TestResult};
use veral_verify::gate::check_red;
use veral_verify::record::{RunRecord, TestOutcome};

fn test(id: &str, result: TestResult, kind: Option<FailureKind>) -> TestOutcome {
    TestOutcome {
        test_id: id.to_string(),
        result,
        skip_reason: None,
        failure_kind: kind,
    }
}

fn record(tests: Vec<TestOutcome>) -> RunRecord {
    RunRecord {
        run_id: "run-a".to_string(),
        tree_fingerprint: "h2:tree".to_string(),
        exit_code: 101,
        tests,
    }
}

const ONE: &str = "crate-a::scenarios s_1::then_1";
const TWO: &str = "crate-a::scenarios s_1::then_2";

fn green() -> RunRecord {
    record(vec![
        test("crate-a::scenarios s_2::then_1", TestResult::Pass, None),
        test(ONE, TestResult::Pass, None),
        test(TWO, TestResult::Pass, None),
    ])
}

fn check(red: &RunRecord) -> Result<(), veral_verify::refusal::Refusal> {
    check_red(red, &green(), "s_1", adapter_for("rust").expect("adapter"))
}

#[test]
fn r125_the_red_run_holds_the_same_claimed_ids_each_failed_with_kind_assert() {
    let assert = |id: &str| test(id, TestResult::Fail, Some(FailureKind::Assert));
    // the tests of another scenario in the red run do not matter, and the order of the records does not either
    assert!(
        check(&record(vec![
            assert(TWO),
            assert(ONE),
            test("module::unit", TestResult::Pass, None)
        ]))
        .is_ok()
    );
    let missing = check(&record(vec![assert(ONE)])).expect_err("an id is missing");
    assert!(missing.message().contains(TWO), "{missing}");
    let extra = check(&record(vec![
        assert(ONE),
        assert(TWO),
        assert("crate-a::scenarios s_1::then_3"),
    ]))
    .expect_err("an id that the green run does not hold");
    assert!(extra.message().contains("then_3"), "{extra}");
    let passed =
        check(&record(vec![assert(ONE), test(TWO, TestResult::Pass, None)])).expect_err("a pass is not red");
    assert!(passed.message().contains(TWO), "{passed}");
    let skipped =
        check(&record(vec![assert(ONE), test(TWO, TestResult::Skip, None)])).expect_err("a skip is not red");
    assert!(skipped.message().contains(TWO), "{skipped}");
    assert!(
        check(&record(Vec::new())).is_err(),
        "a red run with no test of the scenario is no red run"
    );
}

#[test]
fn r64_a_failure_of_kind_other_is_not_red_and_the_refusal_names_the_fix() {
    let other = check(&record(vec![
        test(ONE, TestResult::Fail, Some(FailureKind::Assert)),
        test(TWO, TestResult::Fail, Some(FailureKind::Other)),
    ]))
    .expect_err("kind other");
    assert!(other.message().contains(TWO), "{other}");
    assert!(
        other
            .message()
            .contains("assert without a message, or with assert_eq!/assert_ne!"),
        "the message names the fix: {other}"
    );
    let none = check(&record(vec![
        test(ONE, TestResult::Fail, None),
        test(TWO, TestResult::Fail, Some(FailureKind::Assert)),
    ]))
    .expect_err("no failure kind");
    assert!(none.message().contains(ONE), "{none}");
}
