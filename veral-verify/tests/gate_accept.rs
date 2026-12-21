//! `accept` (R-5, R-7, R-8, R-60, R-63, R-64, R-79, R-80, R-82, R-97, R-99, R-117, R-124, R-126, R-139, R-141,
//! R-142, R-143, R-150, R-156). The tests run the whole path on a project of files: a run, an accept, a read of what
//! was written.
#![cfg(unix)]
mod common;

use common::project::{BY, Opts, Project, fail_other, pass, skip};
use serde_json::json;
use veral_verify::accept::{AcceptRequest, HarnessAcceptRequest, accept, accept_harness};
use veral_verify::closed::{EventKind, EvidenceKind, RedKind};
use veral_verify::config::Config;
use veral_verify::event::{
    ACCEPTANCE_ERROR_SIDE, ACCEPTANCE_PROPERTY, ACCEPTANCE_VERDICT, ACTION_TOOL, Event,
};
use veral_verify::hash::h2;
use veral_verify::json::canonical;
use veral_verify::lock::Lock;

const ONE: &str = "crate-a::scenarios s_1::then_1";
const TWO: &str = "crate-a::scenarios s_1::then_2";

fn lock_of(project: &Project) -> Lock {
    Lock::read(&project.bind_file("lock")).expect("a lock")
}

fn events_of(project: &Project) -> Vec<Event> {
    Event::read_all(&project.bind_file("events")).expect("events")
}

fn refused(result: Result<veral_verify::accept::Accepted, veral_verify::refusal::Refusal>) -> String {
    result.expect_err("a refusal").message().to_string()
}

#[test]
fn r5_r7_r79_r80_the_lock_row_holds_the_pin_the_hashes_the_test_ids_one_red_kind_and_who_accepted() {
    let mut project = Project::new();
    project.accepted_tdd();
    let lock = lock_of(&project);
    let row = lock.row("S-1").expect("a row");
    let config = Config::read_file(&project.config()).expect("config");
    assert_eq!(
        row.scenario_pin, "scen-1",
        "the first 12 hex digits of the scenario's hash"
    );
    assert_eq!(
        row.requirements.iter().collect::<Vec<_>>(),
        [(&"R-1".to_string(), &"h2:req-1".to_string())]
    );
    assert_eq!(row.test_ids, [ONE, TWO]);
    assert_eq!(row.red_kind, RedKind::Tdd);
    assert_eq!(row.accepted_by, BY);
    assert_eq!(row.test_file_hash, h2(Project::scenario_text("S-1").as_bytes()));
    assert_eq!(row.root_hash, config.root("root-a").expect("root").hash);
    assert_eq!(row.spec_hash, config.spec("spec-a").expect("spec").hash);
    assert!(
        row.harness_hash.starts_with("h2:") && row.harness_hash.len() == 67,
        "{}",
        row.harness_hash
    );
}

#[test]
fn r117_the_lock_row_holds_the_hash_of_each_term_one_hop_and_no_term_beyond() {
    let mut project = Project::new();
    project.add_field("Term", "t-a", "broader", "t-c");
    project.spec_term("t-c");
    project.accepted_none();
    let lock = lock_of(&project);
    let terms: Vec<(&String, &String)> = lock.row("S-1").expect("row").terms.iter().collect();
    assert_eq!(
        terms,
        [
            (&"t-a".to_string(), &"h2:t-a".to_string()),
            (&"t-b".to_string(), &"h2:t-b".to_string())
        ],
        "the system and the uses of the requirement, and not the broader Term of one of them"
    );
}

#[test]
fn r8_r99_r124_the_event_holds_the_record_digests_and_the_red_commit_and_no_other_file_holds_the_commit() {
    let mut project = Project::new();
    let green = project.accepted_tdd();
    let events = events_of(&project);
    assert_eq!(events.len(), 1);
    let red_run = "run-1";
    let digest = |run_id: &str| h2(&std::fs::read(project.record(run_id)).expect("record"));
    assert_eq!(
        events[0].record_digests,
        [digest(red_run), digest(&green)],
        "red first, then green"
    );
    assert_eq!(events[0].run_ids, [red_run, green.as_str()], "the same order");
    assert_eq!(events[0].red_commit.as_deref(), Some("commit-a"));
    for file in project.scratch.files() {
        let text = std::fs::read_to_string(project.scratch.path().join(&file)).unwrap_or_default();
        assert_eq!(
            text.contains("commit-a"),
            file == "locks/veral.root-a.events",
            "the commit id is in the event and in no other file: {file}"
        );
    }
    // a red kind with no red run records one digest
    let mut other = Project::new();
    other.accepted_none();
    assert_eq!(events_of(&other)[0].record_digests.len(), 1);
    assert_eq!(events_of(&other)[0].red_commit, None);
}

#[test]
fn r143_r156_the_event_has_the_entry_fields_and_the_fixed_values_of_an_acceptance() {
    let mut project = Project::new();
    project.accepted_tdd();
    let event = &events_of(&project)[0];
    assert_eq!(event.kind, EventKind::TestResult);
    assert_eq!(event.subject, "S-1");
    assert_eq!(event.root.as_deref(), Some("root-a"));
    assert_eq!(event.evidence_kind, EvidenceKind::ExecutedExamples);
    assert_eq!(
        (
            event.property.as_str(),
            event.verdict.as_str(),
            event.error_side.as_str()
        ),
        ("tests-bound-to-scenario", "pass", "false-green")
    );
    assert_eq!(
        (ACCEPTANCE_PROPERTY, ACCEPTANCE_VERDICT, ACCEPTANCE_ERROR_SIDE),
        ("tests-bound-to-scenario", "pass", "false-green")
    );
    let roles: Vec<&str> = event.inputs.keys().map(String::as_str).collect();
    assert_eq!(
        roles,
        [
            "harness",
            "requirements",
            "root",
            "scenario",
            "spec",
            "terms",
            "test_file",
            "test_ids",
            "tree"
        ]
    );
    assert_eq!(event.inputs["scenario"], "h2:scen-1");
    assert_eq!(
        event.inputs["tree"],
        project.fingerprint(),
        "the tree of the green run"
    );
    let key_pre_image = canonical(&json!({"hash_scheme": "h2", "inputs": event.inputs, "tool": ACTION_TOOL}));
    assert_eq!(
        event.key,
        h2(key_pre_image.as_bytes()),
        "the key is the hash of the input hashes and the versions"
    );
    assert_eq!(ACTION_TOOL, "veral/1");
    assert_eq!(event.accepted_by.as_deref(), Some(BY));
    assert_eq!(event.red_kind, Some(RedKind::Tdd));
}

#[test]
fn r79_a_scenario_has_one_red_kind_that_the_binder_knows_and_that_fits_its_evidence() {
    let mut project = Project::new();
    let green = project.green();
    for kind in ["demo", "none"] {
        let mut opts = Opts::new(&green);
        opts.kind = kind;
        project.accept_with(&opts).expect(kind);
    }
    for kind in ["mutant", "future", "", "tdd,none"] {
        let mut opts = Opts::new(&green);
        opts.kind = kind;
        refused(project.accept_with(&opts));
    }
    let mut opts = Opts::new(&green);
    opts.kind = "tdd";
    let message = refused(project.accept_with(&opts));
    assert!(
        message.contains("red record"),
        "tdd needs a red record: {message}"
    );
    let red = project.run_cases(&project.s1_fail()).0;
    let mut opts = Opts::new(&green);
    opts.red = Some(&red);
    let message = refused(project.accept_with(&opts));
    assert!(
        message.contains("tdd"),
        "a red record goes only with tdd: {message}"
    );
}

#[test]
fn r63_r64_r125_tdd_needs_a_red_run_in_which_each_test_failed_by_assertion() {
    let mut project = Project::new();
    let green = project.green();
    let (stubbed, result) = project.run_cases(&[
        fail_other("root-a", "s_1::then_1"),
        fail_other("root-a", "s_1::then_2"),
    ]);
    result.expect("a valid run");
    let mut opts = Opts::new(&green);
    opts.kind = "tdd";
    opts.red = Some(&stubbed);
    let message = refused(project.accept_with(&opts));
    assert!(
        message.contains("assert without a message, or with assert_eq!/assert_ne!"),
        "{message}"
    );
    let (partial, result) = project.run_cases(&[
        common::project::fail_assert("root-a", "s_1::then_1"),
        pass("s_1::then_2"),
    ]);
    result.expect("a valid run");
    opts.red = Some(&partial);
    assert!(refused(project.accept_with(&opts)).contains(TWO));
    assert_eq!(project.bind_file("lock"), "", "a refused accept writes nothing");
}

#[test]
fn r123_r124_a_tdd_acceptance_names_the_red_commit_in_its_event_only() {
    let mut project = Project::new();
    project.accepted_tdd();
    let line = project.bind_file("events");
    assert!(line.contains("\"red_commit\":\"commit-a\""), "{line}");
    assert!(
        !project.bind_file("lock").contains("commit"),
        "the lock row holds no commit id"
    );
    let record = std::fs::read_to_string(project.record("run-1")).expect("record");
    assert!(!record.contains("commit"), "a run record holds no commit id");
}

/// A red run on the tree as it is, the red commit of it, then the change of the scenario file and a green run; returns the red run
/// id and the green one.
fn red_then_green(project: &mut Project, after_the_commit: impl Fn(&Project)) -> (String, String) {
    let red_cases = project.s1_fail();
    let (red, result) = project.run_cases(&red_cases);
    result.expect("a valid red run");
    project.commit_red();
    after_the_commit(project);
    project.write_in_root("src/lib.rs", "// Placeholder line G\n");
    let green = project.green();
    (red, green)
}

fn tdd_opts<'a>(green: &'a str, red: &'a str) -> Opts<'a> {
    let mut opts = Opts::new(green);
    opts.kind = "tdd";
    opts.red = Some(red);
    opts
}

#[test]
fn r63_a_red_run_is_of_the_current_file_so_a_scenario_file_that_differs_at_the_red_commit_is_refused() {
    let mut project = Project::new();
    let (red, green) = red_then_green(&mut project, |project| {
        project.write_in_root(
            "tests/scenarios/s_1.rs",
            &format!("{}// Placeholder line X\n", Project::scenario_text("S-1")),
        );
    });
    let at_red = h2(Project::scenario_text("S-1").as_bytes());
    let now = h2(project.read_in_root("tests/scenarios/s_1.rs").as_bytes());
    assert_ne!(at_red, now);
    // the file was changed after the commit: the commit holds the first text
    let message = refused(project.accept_with(&tdd_opts(&green, &red)));
    assert!(message.contains("root-a/tests/scenarios/s_1.rs"), "{message}");
    assert!(message.contains(&at_red), "the hash at the red commit: {message}");
    assert!(message.contains(&now), "the hash now: {message}");
    assert_eq!(project.bind_file("lock"), "", "nothing was written");
    assert_eq!(project.bind_file("events"), "");
}

#[test]
fn r63_a_scenario_file_that_is_not_in_the_red_commit_is_refused() {
    let mut project = Project::new();
    let red_cases = project.s1_fail();
    let (red, result) = project.run_cases(&red_cases);
    result.expect("a valid red run");
    let file = project.path("cfg/root-a/tests/scenarios/s_1.rs");
    std::fs::remove_file(&file).expect("the file is taken away for the commit");
    project.commit_red();
    project.write_in_root("tests/scenarios/s_1.rs", &Project::scenario_text("S-1"));
    project.write_in_root("src/lib.rs", "// Placeholder line G\n");
    let green = project.green();
    let message = refused(project.accept_with(&tdd_opts(&green, &red)));
    assert!(message.contains("root-a/tests/scenarios/s_1.rs"), "{message}");
    assert!(message.contains("not in the red commit"), "{message}");
    assert_eq!(project.bind_file("lock"), "", "nothing was written");
}

#[test]
fn r67_a_scenario_file_that_changed_after_its_red_run_withholds_the_red_kind_tdd() {
    let mut project = Project::new();
    let (red, green) = red_then_green(&mut project, |project| {
        project.write_in_root(
            "tests/scenarios/s_1.rs",
            &format!("{}\n#[test]\nfn then_3() {{}}\n", Project::scenario_text("S-1")),
        );
    });
    refused(project.accept_with(&tdd_opts(&green, &red)));
    assert_eq!(project.bind_file("lock"), "", "no row holds tdd");
    // the same file, run green as it is, is accepted without the red kind tdd, and the row says so
    project.accept_with(&Opts::new(&green)).expect("accepted as none");
    assert_eq!(lock_of(&project).row("S-1").expect("row").red_kind, RedKind::None);
}

#[test]
fn r63_the_red_kind_tdd_needs_the_repository_of_the_red_commit() {
    let mut project = Project::new();
    let red_cases = project.s1_fail();
    let (red, result) = project.run_cases(&red_cases);
    result.expect("a valid red run");
    project.commit_red();
    project.write_in_root("src/lib.rs", "// Placeholder line G\n");
    let green = project.green();
    let (green_file, red_file) = (project.record(&green), project.record(&red));
    let message = accept(&AcceptRequest {
        config: &project.config(),
        root: "root-a",
        spec_json: &project.spec_json(),
        scenario: "S-1",
        lock_folder: &project.path("locks"),
        record_folder: &project.path("records"),
        green: &green_file,
        red: Some(&red_file),
        red_kind: "tdd",
        red_commit: Some("commit-a"),
        repo: None,
        approval: None,
        by: BY,
    })
    .expect_err("refused")
    .message()
    .to_string();
    assert!(message.contains("--repo"), "{message}");
    assert_eq!(project.bind_file("lock"), "", "nothing was written");
}

#[test]
fn r82_a_scenario_file_that_is_still_a_stub_is_not_accepted() {
    let mut project = Project::new();
    let green = project.green();
    let stub = "//! veral: spec-a:S-1\n//! veral-stub: remove this line when the tests are written.\n";
    project.write_in_root("tests/scenarios/s_1.rs", stub);
    let message = refused(project.accept_with(&Opts::new(&green)));
    assert!(message.contains("stub"), "{message}");
}

#[test]
fn r1_a_scenario_with_no_scenario_file_that_claims_it_is_not_accepted() {
    let mut project = Project::new();
    let green = project.green();
    project.write_in_root("tests/scenarios/s_1.rs", "//! veral: spec-a:S-2\n");
    assert!(refused(project.accept_with(&Opts::new(&green))).contains("scenario file"));
    std::fs::remove_file(project.path("cfg/root-a/tests/scenarios/s_1.rs")).expect("remove");
    assert!(refused(project.accept_with(&Opts::new(&green))).contains("scenario file"));
    let mut opts = Opts::new(&green);
    opts.scenario = "S-9";
    assert!(refused(project.accept_with(&opts)).contains("S-9"));
}

#[test]
fn r126_the_green_record_is_of_this_tree_and_every_test_of_the_scenario_passed() {
    let mut project = Project::new();
    let old = project.green();
    project.write_in_root("src/lib.rs", "// Placeholder line H\n");
    assert!(
        refused(project.accept_with(&Opts::new(&old))).contains("another tree"),
        "a record of an old tree"
    );
    let (failed, _) = project.run_cases(&[
        common::project::fail_assert("root-a", "s_1::then_1"),
        pass("s_1::then_2"),
    ]);
    assert!(refused(project.accept_with(&Opts::new(&failed))).contains("passed"));
    let (skipped, _) = project.run_cases(&[pass("s_1::then_1"), skip("s_1::then_2")]);
    assert!(refused(project.accept_with(&Opts::new(&skipped))).contains("passed"));
    let (other, _) = project.run_cases(&[pass("s_2::then_1"), pass("s_1::then_1"), pass("s_1::then_2")]);
    let mut opts = Opts::new(&other);
    opts.scenario = "S-1";
    project
        .accept_with(&opts)
        .expect("the tests of other scenarios in the record are no reason");
    project.forge_record(
        "job-quiet",
        &project.fingerprint(),
        3,
        &[(ONE, "pass"), (TWO, "pass")],
    );
    assert!(
        refused(project.accept_with(&Opts::new("job-quiet"))).contains("exited"),
        "a failing command with no failing test"
    );
    project.forge_record(
        "job-empty",
        &project.fingerprint(),
        0,
        &[("crate-a::scenarios module::unit", "pass")],
    );
    assert!(refused(project.accept_with(&Opts::new("job-empty"))).contains("no claimed test"));
}

#[test]
fn r150_under_stubs_ids_the_tests_are_named_then_n_for_a_then_line_of_the_scenario() {
    for names in [
        ["s_1::first_test", "s_1::then_2"],
        ["s_1::then_1", "s_1::then_3"],
        ["s_1::then_1", "s_1::then_0"],
        ["s_1::then_01", "s_1::then_2"],
        ["s_1::then_1", "s_1::inner::then_2"],
    ] {
        let mut project = Project::new();
        let (job, result) = project.run_cases(&names.map(pass));
        result.expect("a valid run");
        let message = refused(project.accept_with(&Opts::new(&job)));
        assert!(message.contains("then_<n>"), "{names:?}: {message}");
        assert_eq!(project.bind_file("lock"), "");
    }
    // with `stubs lines` any name is the author's
    let mut project = Project::build_with(&[("root-a", "new")], "lines");
    let (job, result) = project.run_cases(&["s_1::first_test", "s_1::second_test"].map(pass));
    result.expect("a valid run");
    project
        .accept_with(&Opts::new(&job))
        .expect("names are free under stubs lines");
}

#[test]
fn r150_under_stubs_ids_a_test_with_no_then_line_and_a_then_line_with_no_test_are_each_refused_alone() {
    // the scenario has two `then` lines; each run breaks the naming in one way only, so the other check cannot catch it
    for (names, fragment) in [
        (
            ["s_1::then_1", "s_1::then_2", "s_1::then_3"].as_slice(),
            "is not named then_<n>",
        ),
        (["s_1::then_1"].as_slice(), "is missing (stubs ids)"),
    ] {
        let mut project = Project::new();
        let cases: Vec<String> = names.iter().map(|name| pass(name)).collect();
        let (job, result) = project.run_cases(&cases);
        result.expect("a valid run");
        let message = refused(project.accept_with(&Opts::new(&job)));
        assert!(message.contains(fragment), "{names:?}: {message}");
        assert_eq!(project.bind_file("lock"), "");
    }
}

#[test]
fn r60_a_changed_requirement_is_accepted_only_with_an_approval_reference() {
    let mut project = Project::new();
    project.accepted_none();
    project.set_hash("Requirement", "R-1", "h2:req-1b");
    let green = project.green();
    let message = refused(project.accept_with(&Opts::new(&green)));
    assert!(message.contains("--approval"), "{message}");
    let mut opts = Opts::new(&green);
    opts.approval = Some("ref-a");
    project.accept_with(&opts).expect("accepted with an approval");
    assert_eq!(events_of(&project)[1].approval.as_deref(), Some("ref-a"));
    assert_eq!(
        lock_of(&project).row("S-1").expect("row").requirements["R-1"],
        "h2:req-1b"
    );
    // a scenario changed, not a requirement: no approval is needed
    project.set_hash("Scenario", "S-1", "h2:scen-1b");
    let green = project.green();
    project
        .accept_with(&Opts::new(&green))
        .expect("no approval for a scenario");
}

#[test]
fn r60_a_waiver_in_a_requirement_needs_an_approval_reference_at_the_first_accept_too() {
    let mut project = Project::new();
    project.add_field("Requirement", "R-1", "waiver", "Placeholder waiver");
    let green = project.green();
    let message = refused(project.accept_with(&Opts::new(&green)));
    assert!(
        message.contains("waiver") && message.contains("--approval"),
        "{message}"
    );
    assert_eq!(project.bind_file("lock"), "", "nothing was written");
    assert_eq!(project.bind_file("events"), "", "no event was written");
    let mut opts = Opts::new(&green);
    opts.approval = Some("ref-a");
    project.accept_with(&opts).expect("accepted with an approval");
    assert_eq!(events_of(&project)[0].approval.as_deref(), Some("ref-a"));
    // the same waiver again, with nothing changed since: no new word is needed
    project
        .accept_with(&Opts::new(&green))
        .expect("an unchanged waiver needs no new approval");
}

#[test]
fn r60_an_approval_reference_is_one_word_and_not_empty() {
    let mut project = Project::new();
    let green = project.green();
    for approval in ["", "two words", " ref-a", "ref-a\n"] {
        let mut opts = Opts::new(&green);
        opts.approval = Some(approval);
        let message = refused(project.accept_with(&opts));
        assert!(message.contains("approval reference"), "{approval:?}: {message}");
    }
    assert_eq!(project.bind_file("lock"), "", "nothing was written");
}

fn harness_accept(
    project: &Project,
    green: &std::path::Path,
) -> Result<Vec<veral_verify::accept::Accepted>, veral_verify::refusal::Refusal> {
    accept_harness(&HarnessAcceptRequest {
        config: &project.config(),
        root: "root-a",
        spec_json: &project.spec_json(),
        lock_folder: &project.path("locks"),
        record_folder: &project.path("records"),
        green,
        by: BY,
    })
}

#[test]
fn r97_r141_a_harness_accept_takes_a_changed_harness_for_every_scenario_of_the_root() {
    let mut project = Project::new();
    project.add_scenario("S-2", 2);
    let both = [
        pass("s_1::then_1"),
        pass("s_1::then_2"),
        pass("s_2::then_1"),
        pass("s_2::then_2"),
    ];
    let (job, result) = project.run_cases(&both);
    result.expect("a valid run");
    for scenario in ["S-1", "S-2"] {
        let mut opts = Opts::new(&job);
        opts.scenario = scenario;
        project.accept_with(&opts).expect("accepted");
    }
    let before = lock_of(&project);
    project.write_in_root("Cargo.toml", "# Placeholder line J\n");
    let (job, result) = project.run_cases(&both);
    result.expect("a valid run on the new harness");
    let green = project.record(&job);
    let done = harness_accept(&project, &green).expect("accepted");
    assert_eq!(done.len(), 2);
    let after = lock_of(&project);
    for scenario in ["S-1", "S-2"] {
        let (old, new) = (
            before.row(scenario).expect("row"),
            after.row(scenario).expect("row"),
        );
        assert_ne!(
            old.harness_hash, new.harness_hash,
            "the harness hash is the new one"
        );
        assert_eq!(
            (&old.red_kind, &old.test_ids, &old.test_file_hash),
            (&new.red_kind, &new.test_ids, &new.test_file_hash)
        );
    }
    assert_eq!(events_of(&project).len(), 4, "one event for each scenario");
}

#[test]
fn r97_a_harness_accept_refuses_the_whole_root_when_one_scenario_file_changed() {
    let mut project = Project::new();
    project.add_scenario("S-2", 2);
    let both = [
        pass("s_1::then_1"),
        pass("s_1::then_2"),
        pass("s_2::then_1"),
        pass("s_2::then_2"),
    ];
    let (job, result) = project.run_cases(&both);
    result.expect("a valid run");
    for scenario in ["S-1", "S-2"] {
        let mut opts = Opts::new(&job);
        opts.scenario = scenario;
        project.accept_with(&opts).expect("accepted");
    }
    let locked = project.bind_file("lock");
    project.write_in_root(
        "tests/scenarios/s_2.rs",
        &format!("{}// Placeholder line K\n", Project::scenario_text("S-2")),
    );
    let (job, result) = project.run_cases(&both);
    result.expect("a valid run");
    let green = project.record(&job);
    let message = harness_accept(&project, &green)
        .expect_err("refused")
        .message()
        .to_string();
    assert!(message.contains("S-2"), "{message}");
    assert_eq!(project.bind_file("lock"), locked, "no row was changed");
    assert_eq!(
        project.bind_file("events").lines().count(),
        2,
        "no event was written"
    );
}

#[test]
fn r97_a_harness_accept_refuses_the_whole_root_when_the_pin_of_one_scenario_changed_in_the_spec() {
    let mut project = Project::new();
    project.accepted_none();
    let locked = project.bind_file("lock");
    project.set_hash("Scenario", "S-1", "h2:scen-changed");
    let (job, result) = project.run_cases(&Project::s1_pass());
    result.expect("a valid run");
    let message = harness_accept(&project, &project.record(&job))
        .expect_err("refused")
        .message()
        .to_string();
    assert!(
        message.contains("changed in the spec since its accept"),
        "{message}"
    );
    assert_eq!(project.bind_file("lock"), locked, "no row was changed");
}

#[test]
fn r97_r141_a_harness_accept_refuses_a_green_record_whose_tests_are_not_the_tests_of_the_row() {
    let mut project = Project::new();
    project.accepted_none();
    let locked = project.bind_file("lock");
    project.write_in_root("Cargo.toml", "# Placeholder line J\n");
    let (job, result) = project.run_cases(&[pass("s_1::then_1")]);
    result.expect("a valid run");
    let message = harness_accept(&project, &project.record(&job))
        .expect_err("refused")
        .message()
        .to_string();
    assert!(
        message.contains("has tests in the green record that are not the tests of its row"),
        "{message}"
    );
    assert_eq!(project.bind_file("lock"), locked, "no row was changed");
}

#[test]
fn r97_a_harness_accept_of_a_root_with_no_accepted_scenario_is_refused() {
    let mut project = Project::new();
    let (job, result) = project.run_cases(&Project::s1_pass());
    result.expect("a valid run");
    let message = harness_accept(&project, &project.record(&job))
        .expect_err("refused")
        .message()
        .to_string();
    assert!(message.contains("has no accepted scenario"), "{message}");
    assert_eq!(project.bind_file("events"), "", "no event was written");
}

#[test]
fn r97_a_harness_accept_refuses_the_whole_root_when_a_scenario_is_gone_from_the_spec_or_has_no_file() {
    let mut project = Project::new();
    project.add_scenario("S-2", 2);
    let both = [
        pass("s_1::then_1"),
        pass("s_1::then_2"),
        pass("s_2::then_1"),
        pass("s_2::then_2"),
    ];
    let (job, result) = project.run_cases(&both);
    result.expect("a valid run");
    for scenario in ["S-1", "S-2"] {
        let mut opts = Opts::new(&job);
        opts.scenario = scenario;
        project.accept_with(&opts).expect("accepted");
    }
    let locked = project.bind_file("lock");
    std::fs::remove_file(project.path("cfg/root-a/tests/scenarios/s_2.rs")).expect("remove the file");
    let (job, result) = project.run_cases(&Project::s1_pass());
    result.expect("a valid run");
    let message = harness_accept(&project, &project.record(&job))
        .expect_err("refused")
        .message()
        .to_string();
    assert!(
        message.contains("S-2 has no scenario file that claims it"),
        "{message}"
    );
    project.remove_item("Scenario", "S-2");
    let message = harness_accept(&project, &project.record(&job))
        .expect_err("refused")
        .message()
        .to_string();
    assert!(message.contains("S-2 is not in the spec any more"), "{message}");
    assert_eq!(project.bind_file("lock"), locked, "no row was changed");
}

#[test]
fn r97_a_harness_accept_refuses_the_whole_root_when_a_term_of_a_scenario_changed_in_the_spec() {
    let mut project = Project::new();
    project.accepted_none();
    let locked = project.bind_file("lock");
    project.set_hash("Term", "t-a", "h2:t-a-changed");
    let (job, result) = project.run_cases(&Project::s1_pass());
    result.expect("a valid run");
    let message = harness_accept(&project, &project.record(&job))
        .expect_err("refused")
        .message()
        .to_string();
    assert!(
        message.contains("changed in the spec since its accept"),
        "{message}"
    );
    assert_eq!(project.bind_file("lock"), locked, "no row was changed");
}

#[test]
fn r63_the_red_kind_tdd_with_a_red_record_and_no_red_commit_is_refused() {
    let mut project = Project::new();
    let green = project.green();
    let red_cases = project.s1_fail();
    let (red, result) = project.run_cases(&red_cases);
    result.expect("a valid red run");
    let (green_file, red_file) = (project.record(&green), project.record(&red));
    let message = accept(&AcceptRequest {
        config: &project.config(),
        root: "root-a",
        spec_json: &project.spec_json(),
        scenario: "S-1",
        lock_folder: &project.path("locks"),
        record_folder: &project.path("records"),
        green: &green_file,
        red: Some(&red_file),
        red_kind: "tdd",
        red_commit: None,
        repo: None,
        approval: None,
        by: BY,
    })
    .expect_err("refused")
    .message()
    .to_string();
    assert!(
        message.contains("needs the red commit with the red record"),
        "{message}"
    );
    assert_eq!(project.bind_file("lock"), "", "nothing was written");
}

#[test]
fn r126_a_green_record_that_holds_no_test_of_the_scenario_is_refused_whatever_the_stubs_setting() {
    let mut project = Project::build_with(&[("root-a", "new")], "lines");
    project.add_scenario("S-2", 2);
    let (other, result) = project.run_cases(&[pass("s_2::then_1"), pass("s_2::then_2")]);
    result.expect("a valid run");
    let message = refused(project.accept_with(&Opts::new(&other)));
    assert!(message.contains("holds no test of S-1"), "{message}");
    assert_eq!(project.bind_file("lock"), "", "nothing was written");
}

/// The worktrees that git knows in the repository of the project: only its own checkout when none was left behind.
fn worktrees_of(project: &Project) -> usize {
    let output = std::process::Command::new("/usr/bin/git")
        .arg("-C")
        .arg(project.path("cfg"))
        .args(["worktree", "list"])
        .output()
        .expect("git runs");
    String::from_utf8_lossy(&output.stdout).lines().count()
}

/// A red run on one tree, then a change, the red commit and a green run: the red record is not of the red commit's tree.
fn red_of_another_tree(project: &mut Project) -> (String, String, String, String) {
    let red_cases = project.s1_fail();
    let (red, result) = project.run_cases(&red_cases);
    result.expect("a valid red run");
    let red_tree = project.fingerprint();
    project.write_in_root("src/lib.rs", "// Placeholder line H\n");
    project.commit_red();
    let commit_tree = project.fingerprint();
    project.write_in_root("src/lib.rs", "// Placeholder line G\n");
    let green = project.green();
    (red, green, red_tree, commit_tree)
}

#[test]
fn r124_a_red_record_of_another_tree_than_the_red_commit_is_refused_and_no_worktree_is_left() {
    let mut project = Project::new();
    let (red, green, red_tree, commit_tree) = red_of_another_tree(&mut project);
    assert_ne!(red_tree, commit_tree);
    let message = refused(project.accept_with(&tdd_opts(&green, &red)));
    assert_eq!(
        message,
        format!(
            "accept: the red record's tree fingerprint {red_tree} is not the tree fingerprint {commit_tree} of the red commit commit-a; a red run is of the tree at the red commit"
        )
    );
    assert_eq!(project.bind_file("lock"), "", "nothing was written");
    assert_eq!(project.bind_file("events"), "");
    assert_eq!(
        worktrees_of(&project),
        1,
        "the worktree of the red commit is gone"
    );
}

#[test]
fn r124_a_red_record_taken_at_the_red_commit_is_accepted_and_no_worktree_is_left() {
    let mut project = Project::new();
    project.accepted_tdd();
    assert_eq!(lock_of(&project).row("S-1").expect("row").red_kind, RedKind::Tdd);
    assert_eq!(
        worktrees_of(&project),
        1,
        "the worktree of the red commit is gone"
    );
}

/// The refusal of a `tdd` accept of `S-1` that names `commit` as the red commit, in the repository of the folder of the config.
fn refused_red_commit(project: &Project, green: &str, red: &str, commit: &str) -> String {
    let (green_file, red_file) = (project.record(green), project.record(red));
    refused(accept(&AcceptRequest {
        config: &project.config(),
        root: "root-a",
        spec_json: &project.spec_json(),
        scenario: "S-1",
        lock_folder: &project.path("locks"),
        record_folder: &project.path("records"),
        green: &green_file,
        red: Some(&red_file),
        red_kind: "tdd",
        red_commit: Some(commit),
        repo: Some(&project.path("cfg")),
        approval: None,
        by: BY,
    }))
}

#[test]
fn r148_a_red_commit_that_is_not_a_plain_commit_name_is_refused() {
    let mut project = Project::new();
    let (red, green) = red_then_green(&mut project, |_| {});
    for commit in ["-commit-a", "--all", "", "commit a", "commit-a:x"] {
        assert_eq!(
            refused_red_commit(&project, &green, &red, commit),
            format!("gate: the commit `{commit}` is not a commit name")
        );
    }
    assert_eq!(project.bind_file("lock"), "", "nothing was written");
    assert_eq!(project.bind_file("events"), "");
}

#[test]
fn r63_a_red_commit_that_is_not_in_the_repository_is_refused() {
    let mut project = Project::new();
    let (red, green) = red_then_green(&mut project, |_| {});
    let repo = project.path("cfg").canonicalize().expect("the repository");
    assert_eq!(
        refused_red_commit(&project, &green, &red, "commit-z"),
        format!("gate: the commit `commit-z` is not in {}", repo.display())
    );
    assert_eq!(project.bind_file("lock"), "", "nothing was written");
    assert_eq!(project.bind_file("events"), "");
}
