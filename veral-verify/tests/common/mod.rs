//! Helpers shared by the test files: a scratch folder that is removed when it goes out of scope, and sample records built from
//! neutral placeholder words.
#![allow(dead_code)]

#[cfg(unix)]
pub mod project;

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use veral_verify::closed::{EventKind, EvidenceKind, RedKind};
use veral_verify::event::Event;
use veral_verify::lock::LockRow;

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// A folder under the system temporary folder, made for one test and removed at its end (only the folder it made).
pub struct Scratch {
    path: PathBuf,
}

impl Scratch {
    pub fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "veral-test-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&path).expect("the scratch folder is made");
        Self {
            path: path.canonicalize().expect("the scratch folder has a real path"),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Writes a file below the scratch folder, with the folders on its way.
    pub fn write(&self, relative: &str, text: &str) -> PathBuf {
        let target = self.path.join(relative);
        std::fs::create_dir_all(target.parent().expect("a file has a parent")).expect("the folders are made");
        std::fs::write(&target, text).expect("the file is written");
        target
    }

    /// Every file below the scratch folder, as sorted relative paths.
    pub fn files(&self) -> Vec<String> {
        fn walk(folder: &Path, base: &Path, into: &mut Vec<String>) {
            for entry in std::fs::read_dir(folder).expect("the folder is listed") {
                let path = entry.expect("an entry").path();
                if path.is_dir() {
                    walk(&path, base, into);
                } else {
                    into.push(path.strip_prefix(base).expect("inside").display().to_string());
                }
            }
        }
        let mut found = Vec::new();
        walk(&self.path, &self.path, &mut found);
        found.sort();
        found
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

/// Puts something at every name that a temporary file beside `path` can get in this process (the process id and a count that
/// starts at 0; far more counts than a test binary uses), and returns the names.
pub fn at_temporary_names(path: &Path, plant: impl Fn(&Path)) -> Vec<PathBuf> {
    (0..200)
        .map(|count| {
            let mut name = path.as_os_str().to_owned();
            name.push(format!(".tmp-{}-{count}", std::process::id()));
            let name = PathBuf::from(name);
            plant(&name);
            name
        })
        .collect()
}

/// A `spec.json` object that passes the gate and the shape checks.
pub fn spec_value() -> Value {
    json!({
        "format": "veral-spec/1",
        "hash_scheme": "h2",
        "produced_by": {"tool": "veral", "version": "0.2.0"},
        "spec": "spec-a",
        "schema_hash": "h2:0000",
        "digest": "h2:1111",
        "items": [
            {"class": "Requirement", "id": "R-1", "hash": "h2:aaaaaaaaaaaaaaaaaaaaaaaa", "fields": [
                ["status", "draft"], ["waiver", "Placeholder line A"], ["uses", "t-a"]]},
            {"class": "Scenario", "id": "S-1", "hash": "h2:bbbbbbbbbbbbbbbbbbbbbbbb", "fields": [
                ["verifies", "R-1"], ["when", "Placeholder line B"]]}
        ],
        "links": [], "checked": [], "not_checked": [], "map": {"sources": [], "at": []}
    })
}

/// A lock row of neutral placeholder values.
pub fn lock_row(scenario: &str) -> LockRow {
    let mut requirements = BTreeMap::new();
    requirements.insert("R-1".to_string(), "h2:req".to_string());
    let mut terms = BTreeMap::new();
    terms.insert("t-a".to_string(), "h2:term".to_string());
    LockRow {
        scenario: scenario.to_string(),
        scenario_pin: "bbbbbbbbbbbb".to_string(),
        requirements,
        terms,
        test_file_hash: "h2:file".to_string(),
        harness_hash: "h2:harness".to_string(),
        root_hash: "h2:root".to_string(),
        spec_hash: "h2:spec".to_string(),
        test_ids: vec!["then_2".to_string(), "then_1".to_string()],
        red_kind: RedKind::Tdd,
        accepted_by: "role-a".to_string(),
    }
}

/// An acceptance event of neutral placeholder values.
pub fn sample_event() -> Event {
    let mut inputs = BTreeMap::new();
    inputs.insert("scenario".to_string(), "h2:s".to_string());
    inputs.insert("test_file".to_string(), "h2:f".to_string());
    Event {
        kind: EventKind::TestResult,
        key: "h2:key".to_string(),
        subject: "S-1".to_string(),
        inputs,
        property: "Placeholder property".to_string(),
        evidence_kind: EvidenceKind::ExecutedExamples,
        verdict: "pass".to_string(),
        error_side: "Placeholder side".to_string(),
        root: Some("root-a".to_string()),
        red_kind: Some(RedKind::Tdd),
        accepted_by: Some("role-a".to_string()),
        approval: None,
        red_commit: Some("commit-a".to_string()),
        record_digests: vec!["h2:red".to_string(), "h2:green".to_string()],
        run_ids: vec!["run-red".to_string(), "run-green".to_string()],
    }
}

/// A `Scenario` item of `spec.json` that verifies `R-1`, with the given, when and then lines as written.
pub fn scenario_item(id: &str, given: &[&str], when: &str, then: &[&str]) -> Value {
    let mut fields = vec![json!(["verifies", "R-1"])];
    fields.extend(given.iter().map(|line| json!(["given", line])));
    fields.push(json!(["when", when]));
    fields.extend(then.iter().map(|line| json!(["then", line])));
    json!({"class": "Scenario", "id": id, "hash": "h2:cccccccccccccccccccccccc", "fields": fields})
}

/// The text of a `spec.json` of the spec `spec-a` that holds one requirement and these scenario items.
pub fn spec_text(scenarios: &[Value]) -> String {
    let mut value = spec_value();
    let mut items = vec![value["items"][0].clone()];
    items.extend(scenarios.iter().cloned());
    value["items"] = Value::Array(items);
    value.to_string()
}

/// The text of a config of one `Root` named `root-a` (a Rust root) and one `Spec` named `spec-a`. The scenario folder is
/// `tests/scenarios`, the tree is the folder itself and `target` is ignored; the result path is `target/out/junit.xml`.
pub fn config_text(stubs: &str, language: &str) -> String {
    format!(
        "Spec spec-a\n    schema     schema.veral\n    files      spec.veral\n    stubs      {stubs}\n\nRoot root-a\n    spec       spec-a\n    language   {language}\n    origin     new\n    scenarios  tests/scenarios\n    tree       .\n    ignore     target\n    results    target/out/junit.xml\n"
    )
}

/// The sorted names of the keys of a JSON object.
pub fn keys(value: &Value) -> Vec<String> {
    let mut names: Vec<String> = value.as_object().expect("an object").keys().cloned().collect();
    names.sort();
    names
}
