//! Red kinds (R-36, R-64, R-79, R-121): one for each scenario, counted as `red`, and kept apart from the evidence kinds.
mod common;

use common::sample_event;
use veral_verify::closed::{EvidenceKind, FailureKind, RedKind, TestResult};
use veral_verify::record::TestOutcome;
use veral_verify::redkind::{is_red, red_line, single};

fn outcome(result: TestResult, kind: Option<FailureKind>) -> TestOutcome {
    TestOutcome {
        test_id: "binary-a then_1".to_string(),
        result,
        skip_reason: None,
        failure_kind: kind,
    }
}

#[test]
fn r79_a_scenario_has_the_one_red_kind_that_the_seat_names() {
    assert_eq!(single(&["tdd"]).expect("one"), RedKind::Tdd);
    assert_eq!(single(&["demo"]).expect("one"), RedKind::Demo);
    assert_eq!(single(&["none"]).expect("one"), RedKind::None);
}

#[test]
fn r79_no_name_two_names_an_unknown_name_and_mutant_are_each_refused() {
    let refusals: [(&str, &[&str]); 5] = [
        ("no name", &[]),
        ("two names", &["tdd", "demo"]),
        ("the same name twice", &["tdd", "tdd"]),
        ("an unknown name", &["bogus"]),
        ("mutant, which is not built before slice 5", &["mutant"]),
    ];
    for (what, names) in refusals {
        assert!(single(names).is_err(), "{what}");
    }
}

#[test]
fn r36_the_red_kinds_are_counted_under_the_name_red_in_a_fixed_order() {
    let kinds = [RedKind::Tdd, RedKind::None, RedKind::Tdd, RedKind::Demo];
    assert_eq!(red_line(&kinds), "red: tdd 2, demo 1, none 1");
    assert_eq!(red_line(&[]), "red: tdd 0, demo 0, none 0");
    assert_eq!(
        red_line(&[
            RedKind::Mutant,
            RedKind::Unknown("zeta".to_string()),
            RedKind::Unknown("alpha".to_string())
        ]),
        "red: tdd 0, demo 0, none 0, mutant 1, alpha 1, zeta 1",
        "a kind that is built later or not known is counted, never dropped"
    );
}

#[test]
fn r121_evidence_kind_names_only_the_ledgers_five_and_no_red_kind_is_one_of_them() {
    for red in ["tdd", "demo", "mutant", "none"] {
        assert!(
            !EvidenceKind::parse(red).is_known(),
            "{red} is not an evidence kind"
        );
    }
    for evidence in [
        "authority",
        "declared_link",
        "executed_examples",
        "bounded_check",
        "proof",
    ] {
        assert!(
            !RedKind::parse(evidence).is_known(),
            "{evidence} is not a red kind"
        );
    }
    assert!(
        !red_line(&[RedKind::Tdd]).contains("evidence"),
        "the red line never uses the name evidence_kind"
    );
    let mut event = sample_event();
    event.evidence_kind = EvidenceKind::parse("tdd");
    assert!(
        event.to_line().is_err(),
        "a red kind in the place of an evidence kind is refused"
    );
}

#[test]
fn r64_only_a_failed_test_of_kind_assert_is_red() {
    assert!(is_red(&outcome(TestResult::Fail, Some(FailureKind::Assert))));
    assert!(!is_red(&outcome(TestResult::Fail, Some(FailureKind::Other))));
    assert!(!is_red(&outcome(
        TestResult::Fail,
        Some(FailureKind::parse("unknown"))
    )));
    assert!(!is_red(&outcome(TestResult::Fail, None)));
    assert!(!is_red(&outcome(TestResult::Pass, Some(FailureKind::Assert))));
    assert!(!is_red(&outcome(TestResult::Skip, Some(FailureKind::Assert))));
}
