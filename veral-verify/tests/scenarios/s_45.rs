//! veral: binder:S-45
use super::common::project::{Project, fail_assert, pass};

#[test]
fn ignore_the_old_pass_and_report_conflicting_current_runs() {
    let mut project = Project::build(&[("root-a", "existing")]);
    project.accepted_none();
    project.touch_src("Placeholder change");
    project
        .run_cases(&[fail_assert("root-a", "s_1::then_1"), pass("s_1::then_2")])
        .1
        .expect("valid run");
    let first = project.verify(true).expect("a verdict");
    assert!(Project::pair_line(&first, "S-1", "root-a").ends_with("[failing]"));
    project.green();
    let verdict = project.verify(true).expect("a verdict");
    assert_eq!(verdict.code, 1);
    assert!(
        verdict
            .print
            .contains("records root-a: 2 read, 1 of another tree")
    );
    assert!(Project::pair_line(&verdict, "S-1", "root-a").ends_with("[undecided]"));
}
