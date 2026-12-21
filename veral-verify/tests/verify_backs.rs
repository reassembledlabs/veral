//! `verify`: a lock row is backed only by the latest acceptance event of its scenario, in every value that the row holds (R-126,
//! R-128; `FORMATS.md`, section 10, reason `unaccepted`). A row that was edited by hand is not backed.
#![cfg(unix)]
mod common;

use common::project::{Opts, Project};
use serde_json::{Value, json};
use veral_verify::json::canonical;

/// A root of origin `existing` with `S-1` accepted as `none` and run green.
fn bound() -> Project {
    let mut project = Project::build(&[("root-a", "existing")]);
    project.accepted_none();
    project
}

/// The text with its last character changed to another one that is a hex digit.
fn flipped(text: &str) -> String {
    let mut chars: Vec<char> = text.chars().collect();
    let last = chars.last_mut().expect("a last character");
    *last = if *last == 'e' { 'f' } else { 'e' };
    chars.into_iter().collect()
}

/// The lock text with one field of its one row changed: a text by its last character, an object by its first value.
fn edited(lock: &str, field: &str) -> String {
    let mut row: Value = serde_json::from_str(lock.trim()).expect("one row");
    match &mut row[field] {
        Value::String(text) => {
            let changed = flipped(text);
            *text = changed;
        }
        Value::Object(map) => {
            let value = map.values_mut().next().expect("an entry");
            *value = json!("h2:other");
        }
        other => panic!("`{field}` is {other}"),
    }
    format!("{}\n", canonical(&row))
}

#[test]
fn r126_a_hand_edit_of_any_field_that_the_event_backs_makes_the_row_unaccepted() {
    for field in [
        "scenario_pin",
        "test_file_hash",
        "harness_hash",
        "root_hash",
        "spec_hash",
        "requirements",
        "terms",
        "accepted_by",
    ] {
        let project = bound();
        let lock = project.bind_file("lock");
        project.write_bind_file("lock", &edited(&lock, field));
        let verdict = project.verify(false).expect("a verdict");
        let line = Project::pair_line(&verdict, "S-1", "root-a");
        assert!(line.contains("[unaccepted"), "{field}: {line}");
    }
}

#[test]
fn r126_r128_the_latest_event_of_a_scenario_backs_its_row_and_an_older_one_does_not() {
    let mut project = bound();
    let changed = format!("{}// Placeholder line Z\n", Project::scenario_text("S-1"));
    project.write_in_root("tests/scenarios/s_1.rs", &changed);
    let green = project.green();
    project
        .accept_with(&Opts::new(&green))
        .expect("the second accept");
    let verdict = project.verify(false).expect("a verdict");
    assert_eq!(Project::pair_line(&verdict, "S-1", "root-a"), "S-1 root-a: bound");
}
