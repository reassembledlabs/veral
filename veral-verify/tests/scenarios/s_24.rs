//! veral: binder:S-24
use super::common::project::Project;

#[test]
fn distinguish_each_change_and_report_all_three_together() {
    for (file, scenario, requirement, expected) in [
        (true, false, false, "judge-changed"),
        (false, true, false, "stale-scenario"),
        (false, false, true, "stale-requirement"),
        (
            true,
            true,
            true,
            "stale-scenario, stale-requirement, judge-changed",
        ),
    ] {
        let mut project = Project::build(&[("root-a", "existing")]);
        project.accepted_none();
        if file {
            let path = "tests/scenarios/s_1.rs";
            project.write_in_root(path, &(project.read_in_root(path) + "// Placeholder change\n"));
        }
        if scenario {
            project.set_hash("Scenario", "S-1", "h2:changed");
        }
        if requirement {
            project.set_hash("Requirement", "R-1", "h2:changed");
        }
        project.green();
        let verdict = project.verify(true).expect("a verdict");
        assert_eq!(verdict.code, 1);
        let pair = Project::pair_line(&verdict, "S-1", "root-a");
        assert!(pair.ends_with(&format!("[{expected}]")), "{pair}");
    }
}
