//! The commands `stubs` and `run` of the program (R-37, R-45, R-70, R-148): exit 0 when a run record was written or the stubs were
//! made, exit 2 for a refusal or an invalid run.
#![cfg(unix)]
#[path = "../veral-verify/tests/common/mod.rs"]
mod common;

use common::{Scratch, config_text, scenario_item, spec_text};
use std::process::{Command, Output, Stdio};

const FIXTURE: &str = r#"<testsuites><testsuite name="crate-a::scenarios"><testcase name="s_1::then_1" classname="crate-a::scenarios"/><testcase name="module::unit" classname="crate-a::scenarios"><failure type="x"/></testcase></testsuite></testsuites>"#;

fn project() -> Scratch {
    let scratch = Scratch::new();
    scratch.write("cfg/veral.config.veral", &config_text("ids", "rust"));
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
    scratch.write("fixtures/junit.xml", FIXTURE);
    scratch
}

fn program(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_veral"))
        .args(arguments)
        .output()
        .expect("the program runs")
}

/// The arguments of `run`, with `--run-id <id>` when an id is given.
fn run_arguments(scratch: &Scratch, id: Option<&str>, command: &[&str]) -> Vec<String> {
    let path = |name: &str| scratch.path().join(name).display().to_string();
    let mut arguments: Vec<String> = [
        "run",
        &path("cfg/veral.config.veral"),
        "root-a",
        &path("spec.json"),
        &path("records"),
    ]
    .iter()
    .map(ToString::to_string)
    .collect();
    if let Some(id) = id {
        arguments.extend(["--run-id".to_string(), id.to_string()]);
    }
    arguments.push("--".to_string());
    arguments.extend(command.iter().map(ToString::to_string));
    arguments
}

fn call(arguments: &[String]) -> Output {
    let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
    program(&words)
}

/// The record files of the project.
fn records(scratch: &Scratch) -> Vec<String> {
    scratch
        .files()
        .into_iter()
        .filter(|file| file.starts_with("records/"))
        .collect()
}

/// The command that copies the fixture into the result path and exits with 101.
fn copy_and_fail(scratch: &Scratch) -> [String; 5] {
    let fixture = scratch.path().join("fixtures/junit.xml").display().to_string();
    let script = r#"mkdir -p target/out && cp "$1" target/out/junit.xml; exit 101"#;
    ["/bin/sh", "-c", script, "sh", &fixture].map(ToString::to_string)
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).to_string()
}

#[test]
fn r70_stubs_writes_the_files_and_exits_0_and_a_second_call_writes_none() {
    let scratch = project();
    scratch.write(
        "cfg/tests/scenarios/s_1.rs",
        "//! veral: spec-a:S-1\n// an author wrote this\n",
    );
    let spec = scratch.path().join("spec.json").display().to_string();
    let config = scratch
        .path()
        .join("cfg/veral.config.veral")
        .display()
        .to_string();
    let output = program(&["stubs", &config, "root-a", &spec]);
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert_eq!(text(&output.stdout), "stubs root-a: wrote 0, kept 1\n");
    let compiled = spec_text(&[
        scenario_item("S-1", &[], "Placeholder line B", &["Placeholder line C"]),
        scenario_item("S-2", &[], "Placeholder line B", &["Placeholder line C"]),
    ]);
    scratch.write("spec.json", &compiled);
    let output = program(&["stubs", &config, "root-a", &spec]);
    assert_eq!(text(&output.stdout), "stubs root-a: wrote 1, kept 1\n");
    assert!(scratch.path().join("cfg/tests/scenarios/s_2.rs").exists());
}

#[test]
fn r148_stubs_for_a_root_that_is_not_there_or_with_a_missing_argument_is_exit_2() {
    let scratch = project();
    let spec = scratch.path().join("spec.json").display().to_string();
    let config = scratch
        .path()
        .join("cfg/veral.config.veral")
        .display()
        .to_string();
    for (arguments, word) in [
        (vec!["stubs", &config, "root-z", &spec], "root-z"),
        (
            vec!["stubs", &config, "root-a"],
            "stubs <config> <root> <spec.json>",
        ),
    ] {
        let output = program(&arguments);
        assert_eq!(output.status.code(), Some(2), "{arguments:?}");
        assert!(output.stdout.is_empty(), "nothing on standard output");
        assert!(text(&output.stderr).contains(word), "{}", text(&output.stderr));
    }
    assert!(!scratch.path().join("cfg/tests/scenarios/main.rs").exists());
}

#[test]
fn r37_a_run_with_no_run_id_makes_one_from_the_time_and_the_process_id() {
    let mut ids = Vec::new();
    for _ in 0..2 {
        let scratch = project();
        let command = copy_and_fail(&scratch);
        let words: Vec<&str> = command.iter().map(String::as_str).collect();
        let child = Command::new(env!("CARGO_BIN_EXE_veral"))
            .args(run_arguments(&scratch, None, &words))
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the program runs");
        let pid = child.id();
        let output = child.wait_with_output().expect("the program ends");
        assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
        let records = records(&scratch);
        assert_eq!(records.len(), 1, "{records:?}");
        let id = records[0]
            .strip_prefix("records/run.root-a.")
            .and_then(|name| name.strip_suffix(".json"))
            .expect("a record name")
            .to_string();
        let (time, process) = id.split_once('-').expect("time and process id");
        assert!(
            !time.is_empty() && time.chars().all(|each| each.is_ascii_digit()),
            "{id}"
        );
        assert_eq!(process, pid.to_string(), "{id}");
        let text_of_record = std::fs::read_to_string(scratch.path().join(&records[0])).expect("the record");
        assert!(
            text_of_record.contains(&format!("\"run_id\":\"{id}\"")),
            "{text_of_record}"
        );
        ids.push(time.to_string());
    }
    assert_ne!(ids[0], ids[1], "two runs have two ids");
}

#[test]
fn r45_a_run_that_leaves_a_record_is_exit_0_even_when_the_command_failed_and_lists_the_unclaimed_failure() {
    let scratch = project();
    let command = copy_and_fail(&scratch);
    let words: Vec<&str> = command.iter().map(String::as_str).collect();
    let output = call(&run_arguments(&scratch, Some("run-a"), &words));
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    let shown = text(&output.stdout);
    assert!(
        shown.contains("run root-a: run id run-a, claimed 1, record run.root-a.run-a.json\n"),
        "{shown}"
    );
    assert!(
        shown.contains("unclaimed failures: crate-a::scenarios module::unit\n"),
        "{shown}"
    );
    assert!(
        shown.contains("ignore root-a: target, target/out/junit.xml, "),
        "{shown}"
    );
    assert_eq!(records(&scratch), ["records/run.root-a.run-a.json"]);
}

#[test]
fn r48_a_run_id_that_is_not_a_plain_name_is_refused_before_the_command_starts() {
    let scratch = project();
    let marker = scratch.path().join("marker").display().to_string();
    for id in ["../a", "a b", ""] {
        let output = call(&run_arguments(&scratch, Some(id), &["/usr/bin/touch", &marker]));
        assert_eq!(output.status.code(), Some(2), "{id:?}");
        assert!(
            text(&output.stderr).contains("run id"),
            "{id:?}: {}",
            text(&output.stderr)
        );
    }
    assert!(!scratch.path().join("marker").exists());
}

#[test]
fn r30_r78_an_invalid_run_is_exit_2_with_the_reason_on_standard_error_and_no_record() {
    let scratch = project();
    let output = call(&run_arguments(&scratch, None, &["/bin/sh", "-c", "exit 0"]));
    assert_eq!(output.status.code(), Some(2));
    assert!(
        text(&output.stderr).starts_with("invalid run:"),
        "{}",
        text(&output.stderr)
    );
    assert_eq!(records(&scratch), Vec::<String>::new());
}

#[test]
fn r148_a_run_with_no_command_or_no_separator_is_exit_2() {
    let scratch = project();
    let mut arguments = run_arguments(&scratch, Some("run-a"), &[]);
    let output = call(&arguments);
    assert_eq!(output.status.code(), Some(2), "no command");
    assert!(
        text(&output.stderr).contains("command is empty"),
        "{}",
        text(&output.stderr)
    );
    arguments.pop();
    let output = call(&arguments);
    assert_eq!(output.status.code(), Some(2), "no separator");
    assert!(
        text(&output.stderr).contains("veral run <config>"),
        "{}",
        text(&output.stderr)
    );
}
