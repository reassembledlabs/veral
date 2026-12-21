//! `run` (R-37 to R-45, R-48, R-65, R-91, R-93, R-135). The test command is a small shell command that copies a fixture `JUnit`
//! file into the result path. No test starts cargo.
#![cfg(unix)]
mod common;

use common::{Scratch, config_text, scenario_item, spec_text};
use std::path::Path;
use veral_verify::closed::{FailureKind, TestResult};
use veral_verify::config::Config;
use veral_verify::fingerprint::{Outside, checked_fingerprint};
use veral_verify::record::RunRecord;
use veral_verify::refusal::Refusal;
use veral_verify::run::{RunRequest, RunSummary, judge, record_name, run};

const COPY_AND_FAIL: &str = r#"mkdir -p target/out && cp "$1" target/out/junit.xml; exit 101"#;
const COPY_AND_PASS: &str = r#"mkdir -p target/out && cp "$1" target/out/junit.xml; exit 0"#;

fn junit(cases: &str) -> String {
    format!("<testsuites><testsuite name=\"crate-a::scenarios\">{cases}</testsuite></testsuites>")
}

const PASS_1: &str = r#"<testcase name="s_1::then_1" classname="crate-a::scenarios"/>"#;
// The layout of a failing testcase as cargo-nextest writes it (veral-verify/tests/fixtures/nextest-red/junit-observed.xml): the panic is
// the text of the `failure` element.
const FAIL_1: &str = r#"<testcase name="s_1::then_1" classname="crate-a::scenarios"><failure message="m" type="test failure with exit code 101">thread 's_1::then_1' (1) panicked at tests/scenarios/s_1.rs:5:5:
assertion failed: false
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace</failure></testcase>"#;
const PASS_OTHER: &str = r#"<testcase name="module::unit" classname="crate-a::scenarios"/>"#;
const FAIL_OTHER: &str =
    r#"<testcase name="module::unit" classname="crate-a::scenarios"><failure type="x"/></testcase>"#;

struct Project {
    scratch: Scratch,
}

impl Project {
    fn new() -> Self {
        Self::with_config(&config_text("ids", "rust"))
    }

    fn with_config(config: &str) -> Self {
        let scratch = Scratch::new();
        scratch.write("cfg/veral.config.veral", config);
        scratch.write("cfg/src/lib.rs", "// Placeholder line A\n");
        scratch.write("cfg/tests/scenarios/s_1.rs", "//! veral: spec-a:S-1\n");
        scratch.write(
            "spec.json",
            &spec_text(&[scenario_item(
                "S-1",
                &[],
                "Placeholder line B",
                &["Placeholder line C"],
            )]),
        );
        Self { scratch }
    }

    fn path(&self, relative: &str) -> String {
        self.scratch.path().join(relative).display().to_string()
    }

    fn fixture(&self, xml: &str) -> String {
        self.scratch.write("fixtures/junit.xml", &junit(xml));
        self.path("fixtures/junit.xml")
    }

    fn run_with(&self, run_id: &str, records: &str, command: &[String]) -> Result<RunSummary, Refusal> {
        run(&RunRequest {
            run_id: Some(run_id),
            config: &self.scratch.path().join("cfg/veral.config.veral"),
            root: "root-a",
            spec_json: &self.scratch.path().join("spec.json"),
            record_folder: Path::new(records),
            command,
        })
    }

    /// A run with the id `run-a`, with the records beside the config folder.
    fn run(&self, script: &str, xml: &str) -> Result<RunSummary, Refusal> {
        let fixture = self.fixture(xml);
        let marker = self.path("marker");
        self.run_with("run-a", &self.path("records"), &sh(script, &[&fixture, &marker]))
    }

    fn records(&self) -> Vec<String> {
        self.scratch
            .files()
            .into_iter()
            .filter(|file| file.starts_with("records/"))
            .collect()
    }

    fn started(&self) -> bool {
        self.scratch.path().join("marker").exists()
    }
}

fn sh(script: &str, arguments: &[&str]) -> Vec<String> {
    let mut command: Vec<String> = ["/bin/sh", "-c", script, "sh"]
        .iter()
        .map(ToString::to_string)
        .collect();
    command.extend(arguments.iter().map(ToString::to_string));
    command
}

fn assert_invalid(project: &Project, result: &Result<RunSummary, Refusal>, word: &str) {
    let refused = result.as_ref().expect_err("an invalid run is a refusal");
    assert!(refused.message().starts_with("invalid run:"), "{refused}");
    assert!(
        refused.message().contains(word),
        "the reason names `{word}`: {refused}"
    );
    assert!(
        project.records().is_empty(),
        "an invalid run writes no record: {:?}",
        project.records()
    );
}

#[test]
fn r39_r41_a_valid_run_writes_one_record_with_the_run_id_the_fingerprint_the_exit_code_and_the_tests() {
    let project = Project::new();
    let summary = project
        .run(
            &format!("touch \"$2\"; {COPY_AND_FAIL}"),
            &format!("{FAIL_1}{FAIL_OTHER}"),
        )
        .expect("a valid run");
    assert_eq!(project.records(), ["records/run.root-a.run-a.json"]);
    let text = std::fs::read_to_string(&summary.record_file).expect("the record");
    assert_eq!(text, summary.record.to_text());
    let record = RunRecord::read(&text).expect("the record reads back");
    assert_eq!((record.run_id.as_str(), record.exit_code), ("run-a", 101));
    let ids: Vec<&str> = record.tests.iter().map(|test| test.test_id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "crate-a::scenarios module::unit",
            "crate-a::scenarios s_1::then_1"
        ],
        "the tests are in the byte order of their ids (R-39)"
    );
    assert_eq!(record.tests[1].result, TestResult::Fail);
    assert_eq!(record.tests[1].failure_kind, Some(FailureKind::Assert));
    let config = Config::read_file(&project.scratch.path().join("cfg/veral.config.veral")).expect("config");
    let after = checked_fingerprint(
        &project.scratch.path().join("cfg"),
        config.root("root-a").expect("root"),
        Outside {
            record_folder: &project.scratch.path().join("records"),
        },
    )
    .expect("fingerprint");
    assert_eq!(
        record.tree_fingerprint, after.value,
        "the tree did not move, so the record carries its fingerprint"
    );
    assert_eq!(summary.claimed, 1);
    assert_eq!(summary.unclaimed_failures, ["crate-a::scenarios module::unit"]);
    assert_eq!(summary.ignore_line, after_line(&after.ignore_list));
    assert!(project.started());
}

fn after_line(list: &[String]) -> String {
    veral_verify::fingerprint::ignore_line("root-a", list)
}

#[test]
fn r48_a_run_id_that_is_not_a_plain_name_is_refused_and_the_command_is_not_started() {
    let project = Project::new();
    let fixture = project.fixture(PASS_1);
    let long = "j".repeat(129);
    for run_id in ["", "../run", "run/1", "run 1", ".", "..", long.as_str()] {
        let result = project.run_with(
            run_id,
            &project.path("records"),
            &sh(
                &format!("touch \"$2\"; {COPY_AND_PASS}"),
                &[&fixture, &project.path("marker")],
            ),
        );
        assert!(result.is_err(), "{run_id}");
    }
    assert!(!project.started());
}

#[test]
fn r48_the_record_name_is_the_root_and_the_run_id_and_names_that_are_not_plain_are_refused() {
    assert_eq!(
        record_name("root-a", "run-1").expect("name"),
        "run.root-a.run-1.json"
    );
    assert_eq!(
        record_name("root-a", "1795671276-18761").expect("name"),
        "run.root-a.1795671276-18761.json"
    );
    let long = "j".repeat(129);
    for (root, job) in [
        ("root-a", ""),
        ("", "run-1"),
        ("root/a", "job"),
        ("root", "a/b"),
        ("root", ".."),
        ("root", "."),
        ("r", "a b"),
        ("root", long.as_str()),
    ] {
        assert!(record_name(root, job).is_err(), "{root} {job}");
    }
    assert!(
        record_name("root", &"j".repeat(128)).is_ok(),
        "128 characters are allowed"
    );
}

#[test]
fn r48_a_record_is_never_overwritten_and_a_second_run_of_one_id_is_refused_before_its_command_starts() {
    let project = Project::new();
    let first = project.run(COPY_AND_FAIL, FAIL_1).expect("a valid run");
    let before = std::fs::read(&first.record_file).expect("record");
    let second = project.run(&format!("touch \"$2\"; {COPY_AND_PASS}"), PASS_1);
    let refused = second.expect_err("the record is there");
    assert!(refused.message().contains("already"), "{refused}");
    assert!(!project.started(), "the command is not started");
    assert_eq!(std::fs::read(&first.record_file).expect("record"), before);
}

#[test]
fn r38_the_declared_result_paths_are_deleted_before_the_command_starts() {
    let project = Project::new();
    project.scratch.write("cfg/target/out/junit.xml", &junit(PASS_1));
    let result = project.run("exit 0", PASS_1);
    assert_invalid(&project, &result, "result");
    assert!(
        !project.scratch.path().join("cfg/target/out/junit.xml").exists(),
        "the old result is gone"
    );
}

#[test]
fn r38_a_result_path_that_is_a_link_is_removed_and_never_followed() {
    let project = Project::new();
    let outside = project.scratch.write("outside.xml", "outside text");
    std::fs::create_dir_all(project.scratch.path().join("cfg/target/out")).expect("folder");
    std::os::unix::fs::symlink(&outside, project.scratch.path().join("cfg/target/out/junit.xml"))
        .expect("link");
    let result = project.run("exit 0", PASS_1);
    assert_invalid(&project, &result, "result");
    assert_eq!(std::fs::read_to_string(&outside).expect("read"), "outside text");
}

#[test]
fn r38_a_result_path_that_covers_a_tree_path_is_refused_and_nothing_is_deleted_or_started() {
    let config = config_text("ids", "rust")
        .replace("target/out/junit.xml", "src")
        .replace("tree       .", "tree       src/inner");
    let project = Project::with_config(&config);
    project
        .scratch
        .write("cfg/src/inner/a.txt", "Placeholder line A\n");
    let result = project.run(&format!("touch \"$2\"; {COPY_AND_PASS}"), PASS_1);
    let refused = result.expect_err("covers the tree");
    assert!(refused.message().contains("covers"), "{refused}");
    assert!(project.scratch.path().join("cfg/src/inner/a.txt").exists());
    assert!(!project.started());
}

/// A project whose root ignores `ignored` and declares `result` as a second result path, after `target/out/junit.xml`, which holds
/// an old result.
fn with_second_result(ignored: &str, result: &str) -> Project {
    let config = config_text("ids", "rust")
        .replace(
            "ignore     target\n",
            &format!("ignore     target\n    ignore     {ignored}\n"),
        )
        .replace(
            "results    target/out/junit.xml\n",
            &format!("results    target/out/junit.xml\n    results    {result}\n"),
        );
    let project = Project::with_config(&config);
    project.scratch.write("cfg/target/out/junit.xml", "old result");
    project
}

fn link(project: &Project, target: &str, name: &str) {
    let name = project.scratch.path().join(name);
    std::fs::create_dir_all(name.parent().expect("a parent")).expect("folder");
    std::os::unix::fs::symlink(project.scratch.path().join(target), name).expect("link");
}

/// The run of a config and a record folder is refused with `fragment`, the command is not started and nothing is deleted.
fn assert_refused_before_anything(project: &Project, config: &str, records: &str, fragment: &str) {
    let fixture = project.fixture(PASS_1);
    let result = run(&RunRequest {
        run_id: Some("run-a"),
        config: Path::new(&project.path(config)),
        root: "root-a",
        spec_json: &project.scratch.path().join("spec.json"),
        record_folder: Path::new(&project.path(records)),
        command: &sh(
            &format!("touch \"$2\"; {COPY_AND_PASS}"),
            &[&fixture, &project.path("marker")],
        ),
    });
    let refused = result.expect_err(records);
    assert!(refused.message().contains(fragment), "{records}: {refused}");
    assert!(!project.started(), "{records}: the command is not started");
    assert_eq!(
        std::fs::read_to_string(project.scratch.path().join("cfg/target/out/junit.xml")).expect("kept"),
        "old result",
        "{records}: nothing is deleted"
    );
}

const CONFIG: &str = "cfg/veral.config.veral";

#[test]
fn r38_a_result_path_that_is_or_holds_the_record_folder_is_refused_and_nothing_is_deleted_or_started() {
    let holds = "is or holds the record folder";
    // equals, and contains
    for records in ["cfg/target/records", "cfg/target/records/inner"] {
        let project = with_second_result("target", "target/records");
        project.scratch.write("cfg/target/records/old.json", "kept");
        assert_refused_before_anything(&project, CONFIG, records, holds);
        assert!(
            project
                .scratch
                .path()
                .join("cfg/target/records/old.json")
                .exists()
        );
    }
    // other spellings: a record folder that is not there yet, `..`, a link to it, and a link that the path passes through
    let project = with_second_result("target", "target/records");
    assert_refused_before_anything(&project, CONFIG, "cfg/target/records", holds);
    project.scratch.write("cfg/target/records/old.json", "kept");
    assert_refused_before_anything(&project, CONFIG, "cfg/src/../target/records", holds);
    link(&project, "cfg/target/records", "record-link");
    assert_refused_before_anything(&project, CONFIG, "record-link", holds);
    let project = with_second_result("alias", "alias");
    std::fs::create_dir_all(project.scratch.path().join("elsewhere/records")).expect("folder");
    link(&project, "elsewhere", "cfg/alias");
    assert_refused_before_anything(&project, CONFIG, "cfg/alias/records", holds);
}

#[test]
fn r38_a_result_path_that_is_or_holds_a_lock_folder_is_refused_and_nothing_is_deleted_or_started() {
    let holds = "holds a lock or event file";
    for (result, file) in [
        ("target/locks", "cfg/target/locks/veral.root-a.lock"),
        ("target/kept", "cfg/target/kept/deeper/veral.root-b.events"),
        (
            "target/locks/veral.root-a.lock",
            "cfg/target/locks/veral.root-a.lock",
        ),
    ] {
        let project = with_second_result("target", result);
        project.scratch.write(file, "kept");
        assert_refused_before_anything(&project, CONFIG, "records", holds);
        assert!(project.scratch.path().join(file).exists());
    }
    // through a link to the folder that holds the lock folder
    let project = with_second_result("alias", "alias/locks");
    project
        .scratch
        .write("cfg/target/locks/veral.root-a.lock", "kept");
    link(&project, "cfg/target", "cfg/alias");
    assert_refused_before_anything(&project, CONFIG, "records", holds);
    assert!(
        project
            .scratch
            .path()
            .join("cfg/target/locks/veral.root-a.lock")
            .exists()
    );
}

#[test]
fn r38_a_lock_or_event_file_is_known_whatever_the_letter_case_of_its_name() {
    let holds = "holds a lock or event file";
    for (result, file) in [
        (
            "target/locks/Veral.root-a.LOCK",
            "cfg/target/locks/Veral.root-a.LOCK",
        ),
        ("target/kept", "cfg/target/kept/VERAL.root-b.Events"),
    ] {
        let project = with_second_result("target", result);
        project.scratch.write(file, "kept");
        assert_refused_before_anything(&project, CONFIG, "records", holds);
        assert!(project.scratch.path().join(file).exists());
    }
}

// Only on a disk that ignores letter case are the two spellings one file, so this is not built on Linux.
#[cfg(target_os = "macos")]
#[test]
fn r38_a_result_path_in_another_letter_case_than_the_record_folder_or_config_file_is_refused() {
    let project = with_second_result("target", "target/Records");
    project.scratch.write("cfg/target/records/old.json", "kept");
    assert_refused_before_anything(
        &project,
        CONFIG,
        "cfg/target/records",
        "is or holds the record folder",
    );
    assert!(
        project
            .scratch
            .path()
            .join("cfg/target/records/old.json")
            .exists()
    );
    let project = with_second_result("VERAL.Config.veral", "VERAL.Config.veral");
    assert_refused_before_anything(&project, CONFIG, "records", "is or holds the config file");
    assert!(project.scratch.path().join(CONFIG).exists());
}

#[test]
fn r38_a_record_folder_whose_place_cannot_be_told_refuses_the_run_and_nothing_is_deleted_or_started() {
    let project = with_second_result("target", "target/kept");
    assert_refused_before_anything(
        &project,
        CONFIG,
        "nothere/../records",
        "cannot be told apart from the record folder",
    );
}

/// A folder that cannot be read until this is dropped, so that a failing test leaves nothing closed behind.
struct Closed(std::path::PathBuf);

impl Closed {
    fn new(folder: std::path::PathBuf) -> Closed {
        set_mode(&folder, 0o000).expect("closed");
        Closed(folder)
    }
}

impl Drop for Closed {
    fn drop(&mut self) {
        // the folder is gone only if the guard under test let it be deleted, and the test has then already failed
        let _ = set_mode(&self.0, 0o755);
    }
}

fn set_mode(folder: &Path, mode: u32) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(folder, std::fs::Permissions::from_mode(mode))
}

#[test]
fn r38_a_result_folder_that_cannot_be_searched_refuses_the_run_and_nothing_is_deleted_or_started() {
    let project = with_second_result("target", "target/kept");
    project.scratch.write("cfg/target/kept/closed/file", "kept");
    let _closed = Closed::new(project.scratch.path().join("cfg/target/kept/closed"));
    assert_refused_before_anything(&project, CONFIG, "records", "cannot be searched for lock files");
}

#[test]
fn r38_a_result_path_that_is_or_holds_the_config_file_is_refused_and_nothing_is_deleted_or_started() {
    let holds = "is or holds the config file";
    let project = with_second_result("veral.config.veral", "veral.config.veral");
    assert_refused_before_anything(&project, CONFIG, "records", holds);
    link(&project, "cfg", "config-alias");
    assert_refused_before_anything(&project, "config-alias/veral.config.veral", "records", holds);
    assert!(project.scratch.path().join(CONFIG).exists());
    // the config file is a link to a file that a result folder holds
    let project = with_second_result("target", "target/conf");
    std::fs::create_dir_all(project.scratch.path().join("cfg/target/conf")).expect("folder");
    let real = project.scratch.path().join("cfg/target/conf/real.veral");
    std::fs::rename(project.scratch.path().join(CONFIG), &real).expect("moved");
    link(&project, "cfg/target/conf/real.veral", CONFIG);
    assert_refused_before_anything(&project, CONFIG, "records", holds);
    assert!(real.exists());
}

#[test]
fn r38_a_result_path_that_is_git_or_inside_it_is_refused_and_nothing_is_deleted_or_started() {
    let inside = "is `.git` or inside it";
    for (result, ignored) in [(".git", ".git"), (".git/objects", ".git"), (".GIT", ".GIT")] {
        let project = with_second_result(ignored, result);
        project.scratch.write("cfg/.git/objects/kept", "kept");
        assert_refused_before_anything(&project, CONFIG, "records", inside);
        assert!(project.scratch.path().join("cfg/.git/objects/kept").exists());
    }
    let project = with_second_result("alias", "alias/objects");
    project.scratch.write("cfg/.git/objects/kept", "kept");
    link(&project, "cfg/.git", "cfg/alias");
    assert_refused_before_anything(&project, CONFIG, "records", inside);
    assert!(project.scratch.path().join("cfg/.git/objects/kept").exists());
}

#[test]
fn r42_a_tree_that_moved_during_the_run_is_invalid() {
    let project = Project::new();
    let result = project.run(&format!("cp \"$1\" src/lib.rs; {COPY_AND_FAIL}"), FAIL_1);
    assert_invalid(&project, &result, "moved");
}

#[test]
fn r43_a_declared_result_file_that_is_missing_after_the_run_is_invalid() {
    let project = Project::new();
    let result = project.run("exit 0", PASS_1);
    assert_invalid(&project, &result, "result");
}

#[test]
fn r65_a_command_that_fails_with_no_result_file_as_a_compile_failure_does_is_no_red_run() {
    let project = Project::new();
    let result = project.run("exit 101", PASS_1);
    assert_invalid(&project, &result, "result");
}

#[test]
fn r43_a_result_that_is_a_link_or_malformed_is_invalid_and_a_folder_of_results_is_read_whole() {
    let project = Project::new();
    let result = project.run(COPY_AND_PASS, "<testcase");
    assert_invalid(&project, &result, "junit.xml");
    let linked = Project::new();
    let result = linked.run(
        r#"mkdir -p target/out && ln -s "$1" target/out/junit.xml; exit 0"#,
        PASS_1,
    );
    assert_invalid(&linked, &result, "regular file");
}

#[test]
fn r43_a_result_path_that_is_a_folder_is_read_file_by_file_in_name_order() {
    let config = config_text("ids", "rust").replace("target/out/junit.xml", "target/out");
    let project = Project::with_config(&config);
    project.scratch.write(
        "fixtures/b.xml",
        &junit(r#"<testcase name="s_1::then_2" classname="crate-a::scenarios"/>"#),
    );
    project.scratch.write("fixtures/a.xml", &junit(PASS_1));
    project.scratch.write("fixtures/c.txt", "not read");
    let script = r#"mkdir -p target/out && cp "$1/b.xml" "$1/a.xml" "$1/c.txt" target/out/; exit 0"#;
    let summary = project
        .run_with(
            "run-a",
            &project.path("records"),
            &sh(script, &[&project.path("fixtures")]),
        )
        .expect("a valid run");
    let ids: Vec<&str> = summary
        .record
        .tests
        .iter()
        .map(|test| test.test_id.as_str())
        .collect();
    assert_eq!(
        ids,
        ["crate-a::scenarios s_1::then_1", "crate-a::scenarios s_1::then_2"]
    );
}

#[test]
fn r43_a_result_folder_with_no_xml_file_is_a_missing_result() {
    let config = config_text("ids", "rust").replace("target/out/junit.xml", "target/out");
    let project = Project::with_config(&config);
    let result = project.run("mkdir -p target/out; exit 0", PASS_1);
    assert_invalid(&project, &result, "result");
}

#[test]
fn r44_a_run_with_no_claimed_test_is_invalid() {
    let project = Project::new();
    let result = project.run(COPY_AND_PASS, PASS_OTHER);
    assert_invalid(&project, &result, "claimed");
    let none = Project::new();
    let result = none.run(COPY_AND_PASS, "");
    assert_invalid(&none, &result, "claimed");
}

#[test]
fn r1_a_test_of_a_scenario_whose_file_is_not_there_claims_nothing() {
    let project = Project::new();
    std::fs::remove_file(project.scratch.path().join("cfg/tests/scenarios/s_1.rs")).expect("remove");
    let result = project.run(COPY_AND_PASS, PASS_1);
    assert_invalid(&project, &result, "claimed");
}

#[test]
fn r93_a_command_that_fails_while_no_test_fails_is_invalid() {
    let project = Project::new();
    let result = project.run(
        &COPY_AND_PASS.replace("exit 0", "exit 3"),
        &format!("{PASS_1}{PASS_OTHER}"),
    );
    assert_invalid(&project, &result, "no test");
}

#[test]
fn r39_the_tests_of_a_record_are_sorted_by_test_id_in_byte_order_whatever_the_order_of_the_result_file() {
    let case = |name: &str| format!(r#"<testcase name="{name}" classname="crate-a::scenarios"/>"#);
    let wanted = [
        "crate-a::scenarios s_1::then_1",
        "crate-a::scenarios s_1::then_10",
        "crate-a::scenarios s_1::then_2",
        "crate-a::scenarios s_2::then_1",
    ];
    let orders = [
        ["s_2::then_1", "s_1::then_2", "s_1::then_10", "s_1::then_1"],
        ["s_1::then_1", "s_1::then_10", "s_1::then_2", "s_2::then_1"],
    ];
    for names in orders {
        let project = Project::new();
        let xml: String = names.iter().map(|name| case(name)).collect();
        let summary = project
            .run(&format!("touch \"$2\"; {COPY_AND_PASS}"), &xml)
            .expect("a valid run");
        let ids: Vec<&str> = summary
            .record
            .tests
            .iter()
            .map(|test| test.test_id.as_str())
            .collect();
        assert_eq!(ids, wanted, "file order {names:?}");
        let text = std::fs::read_to_string(&summary.record_file).expect("the record");
        let written: Vec<usize> = wanted
            .iter()
            .map(|id| text.find(id).expect("the id is in the record"))
            .collect();
        assert!(
            written.windows(2).all(|pair| pair[0] < pair[1]),
            "the file holds them in that order"
        );
    }
}

#[test]
fn r45_an_unclaimed_failure_alone_does_not_make_the_run_invalid_and_is_listed() {
    let project = Project::new();
    let summary = project
        .run(COPY_AND_FAIL, &format!("{PASS_1}{FAIL_OTHER}"))
        .expect("judged by the claimed tests");
    assert_eq!(summary.unclaimed_failures, ["crate-a::scenarios module::unit"]);
    assert_eq!(summary.claimed, 1);
    assert_eq!(summary.record.tests.len(), 2, "the record holds every test");
    assert_eq!(summary.record.exit_code, 101);
}

#[test]
fn r44_r45_r93_the_judgement_of_a_run_by_its_claimed_tests() {
    use veral_verify::record::TestOutcome;
    let test = |id: &str, result: TestResult| TestOutcome {
        test_id: id.to_string(),
        result,
        skip_reason: None,
        failure_kind: None,
    };
    let claimed = |id: &str| id.starts_with("claimed");
    let good = judge(
        &[
            test("claimed a", TestResult::Pass),
            test("other b", TestResult::Fail),
        ],
        1,
        &claimed,
    )
    .expect("valid");
    assert_eq!(
        (good.claimed, good.unclaimed_failures),
        (1, vec!["other b".to_string()])
    );
    let none = judge(&[test("other b", TestResult::Pass)], 0, &claimed).expect_err("no claimed test");
    assert!(none.contains("claimed"), "{none}");
    let silent = judge(&[test("claimed a", TestResult::Pass)], 2, &claimed)
        .expect_err("failing command, no failing test");
    assert!(silent.contains("no test"), "{silent}");
    let skipped =
        judge(&[test("claimed a", TestResult::Skip)], 1, &claimed).expect_err("a skip is no failure");
    assert!(skipped.contains("no test"), "{skipped}");
    assert!(judge(&[test("claimed a", TestResult::Pass)], 0, &claimed).is_ok());
    assert!(
        judge(&[test("claimed a", TestResult::Fail)], 0, &claimed).is_ok(),
        "a zero exit with a failure in the file is the file's word"
    );
}

#[test]
fn r91_a_record_holds_four_fields_and_no_path_host_user_time_or_commit() {
    let project = Project::new();
    let summary = project.run(COPY_AND_FAIL, FAIL_1).expect("a valid run");
    let text = std::fs::read_to_string(&summary.record_file).expect("record");
    let value: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert_eq!(
        common::keys(&value),
        ["exit_code", "run_id", "tests", "tree_fingerprint"]
    );
    assert_eq!(
        common::keys(&value["tests"][0]),
        ["failure_kind", "outcome", "test_id"]
    );
    assert!(
        !text.contains(&project.scratch.path().display().to_string()),
        "no absolute path: {text}"
    );
    assert!(text.ends_with('\n') && text.matches('\n').count() == 1);
}

#[test]
fn r135_a_record_folder_inside_the_tree_does_not_move_the_fingerprint() {
    let project = Project::new();
    let fixture = project.fixture(PASS_1);
    let mut fingerprints = Vec::new();
    for run_id in ["run-1", "run-2"] {
        let summary = project
            .run_with(
                run_id,
                &project.path("cfg/records"),
                &sh(COPY_AND_PASS, &[&fixture]),
            )
            .expect("a record written inside the tree does not make the tree move");
        assert!(
            summary
                .record_file
                .starts_with(project.scratch.path().join("cfg/records"))
        );
        fingerprints.push(summary.record.tree_fingerprint);
    }
    assert_eq!(
        fingerprints[0], fingerprints[1],
        "the first record does not change the fingerprint of the second run"
    );
}

#[test]
fn r148_a_spec_json_of_another_spec_is_refused_before_the_command_starts() {
    let project = Project::new();
    let other = std::fs::read_to_string(project.scratch.path().join("spec.json"))
        .expect("spec.json")
        .replace("\"spec\":\"spec-a\"", "\"spec\":\"spec-z\"");
    project.scratch.write("spec.json", &other);
    let result = project.run(&format!("touch \"$2\"; {COPY_AND_PASS}"), PASS_1);
    assert!(result.expect_err("another spec").message().contains("spec-a"));
    assert!(!project.started());
}

#[test]
fn r37_a_command_that_is_empty_or_cannot_start_is_refused_and_leaves_no_record() {
    let project = Project::new();
    let none = project.run_with("run-a", &project.path("records"), &[]);
    assert!(none.is_err());
    let missing = project.run_with(
        "run-a",
        &project.path("records"),
        &["/nonexistent/program".to_string()],
    );
    assert!(
        missing
            .expect_err("cannot start")
            .message()
            .contains("cannot start")
    );
    assert!(project.records().is_empty(), "no record is written");
}
