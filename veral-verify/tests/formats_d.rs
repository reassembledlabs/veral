//! `FORMATS.md`, sections 5 and 10, against the code of stage D1: the examples in the blocks marked `example <name>` are what
//! `verify` and `accept` write, and the bytes that the text of the harness hash names are the bytes of the code.
#![cfg(unix)]
mod common;

use common::project::Project;
use serde_json::{Value, json};
use veral_verify::event::Event;
use veral_verify::hash::h2;
use veral_verify::json::canonical;

const DOCUMENT: &str = include_str!("../FORMATS.md");

/// The text of the block marked `example <name>` in `FORMATS.md`, without its fence lines.
fn example(name: &str) -> String {
    let start = format!("```example {name}\n");
    let from = DOCUMENT
        .find(&start)
        .unwrap_or_else(|| panic!("FORMATS.md has no block `example {name}`"))
        + start.len();
    let length = DOCUMENT[from..].find("\n```").expect("the block is closed");
    DOCUMENT[from..from + length].to_string()
}

/// A root of origin `existing` with `S-1` accepted as `none`.
fn accepted(scenario_folder_extra: Option<(&str, &str)>) -> Project {
    let mut project = Project::build(&[("root-a", "existing")]);
    if let Some((relative, text)) = scenario_folder_extra {
        project.write_in_root(relative, text);
    }
    project.accepted_none();
    project
}

fn the_event(project: &Project) -> Event {
    let events = Event::read_all(&project.bind_file("events")).expect("events");
    assert_eq!(events.len(), 1);
    events[0].clone()
}

#[test]
fn the_verdict_lines_of_the_document_are_what_verify_writes() {
    let project = accepted(None);
    let verdict = project.verify(false).expect("a verdict");
    assert_eq!(verdict.file, format!("{}\n", example("verdict-lines")));
    let strict = project.verify(true).expect("a verdict");
    assert_eq!(strict.file, verdict.file, "the same in both modes");
}

#[test]
fn the_acceptance_values_of_the_document_are_what_accept_writes() {
    let project = accepted(None);
    let event = the_event(&project);
    let line: Value = serde_json::from_str(&event.to_line().expect("line")).expect("JSON");
    let written = [
        ("kind", line["kind"].clone()),
        ("evidence_kind", line["claim"]["evidence_kind"].clone()),
        ("property", line["claim"]["property"].clone()),
        ("verdict", line["claim"]["verdict"].clone()),
        ("error_side", line["claim"]["error_side"].clone()),
    ];
    let lines = example("acceptance-values");
    let mut documented = lines.lines();
    for (name, value) in written {
        assert_eq!(
            documented.next().expect("a line"),
            format!("{name} {}", value.as_str().expect("a string"))
        );
    }
    assert_eq!(documented.next(), Some("tool veral/1"));
    assert_eq!(documented.next(), None, "no value is left out of the code");
}

#[test]
fn the_inputs_have_nine_roles_and_the_key_is_the_hash_of_the_canonical_object_of_the_document() {
    let project = accepted(None);
    let event = the_event(&project);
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
    let object = json!({"hash_scheme": "h2", "inputs": event.inputs, "tool": "veral/1"});
    assert_eq!(event.key, h2(canonical(&object).as_bytes()));
    assert!(DOCUMENT.contains("{\"hash_scheme\":\"h2\",\"inputs\":<the inputs>,\"tool\":\"veral/1\"}"));
}

/// The pairs of the document: the path, 0x00, the file hash, 0x0A, in the byte order of the paths.
fn pre_image(pairs: &[(&str, &str)]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for (path, text) in pairs {
        bytes.extend_from_slice(path.as_bytes());
        bytes.push(0);
        bytes.extend_from_slice(h2(text.as_bytes()).as_bytes());
        bytes.push(b'\n');
    }
    bytes
}

#[test]
fn the_harness_hash_is_the_hash_of_the_pairs_of_the_document_without_the_scenario_files() {
    let project = accepted(None);
    let expected = h2(&pre_image(&[
        ("root-a/Cargo.toml", "# Placeholder line F\n"),
        ("root-a/tests/scenarios/main.rs", "mod s_1;\n"),
    ]));
    assert_eq!(the_event(&project).inputs["harness"], expected);
    let row_hash = veral_verify::lock::Lock::read_file(&project.path("locks/veral.root-a.lock"))
        .expect("lock")
        .row("S-1")
        .expect("row")
        .harness_hash
        .clone();
    assert_eq!(row_hash, expected, "the row and the event hold the same hash");
}

#[test]
fn a_helper_in_the_scenario_folder_is_in_the_harness_hash_and_a_scenario_file_is_not() {
    let project = accepted(Some(("tests/scenarios/helper.rs", "// Placeholder line H\n")));
    let expected = h2(&pre_image(&[
        ("root-a/Cargo.toml", "# Placeholder line F\n"),
        ("root-a/tests/scenarios/helper.rs", "// Placeholder line H\n"),
        ("root-a/tests/scenarios/main.rs", "mod s_1;\n"),
    ]));
    assert_eq!(the_event(&project).inputs["harness"], expected);
}
