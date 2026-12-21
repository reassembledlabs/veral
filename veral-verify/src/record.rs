//! The run record: the file the binder writes after a run (Term `run-record`). It holds the run id, the tree fingerprint, the
//! child exit code and the neutral outcomes of the tests, and nothing else: no timestamp, absolute path, host or user name, or
//! commit id.

use crate::closed::{FailureKind, SkipReason, TestResult};
use crate::json;
use crate::refusal::Refusal;
use serde_json::{Map, Value, json};

/// What one test did in a run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestOutcome {
    /// The test id as the runner reports it.
    pub test_id: String,
    /// Pass, fail or skip.
    pub result: TestResult,
    /// The reason of a skip; an unknown reason is kept.
    pub skip_reason: Option<SkipReason>,
    /// The failure kind of a failed test.
    pub failure_kind: Option<FailureKind>,
}

/// A run record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunRecord {
    /// The id of the run.
    pub run_id: String,
    /// The tree fingerprint at the run.
    pub tree_fingerprint: String,
    /// The exit code of the child.
    pub exit_code: i64,
    /// The tests, in the order written.
    pub tests: Vec<TestOutcome>,
}

impl RunRecord {
    /// Reads a run record; a missing field or a field of the wrong kind is a refusal, an unknown value in a closed list is kept.
    pub fn read(text: &str) -> Result<Self, Refusal> {
        let what = "run record";
        let object = json::parse_object(text, what)?;
        let run_id = json::required_string(&object, "run_id", what)?;
        let tree_fingerprint = json::required_string(&object, "tree_fingerprint", what)?;
        let exit_code = json::required(&object, "exit_code", what)?
            .as_i64()
            .ok_or_else(|| Refusal::new(format!("{what}: the field `exit_code` is not an integer")))?;
        let mut tests = Vec::new();
        for value in json::required_array(&object, "tests", what)? {
            let Value::Object(entry) = value else {
                return Err(Refusal::new(format!(
                    "{what}: an entry of `tests` is not an object"
                )));
            };
            tests.push(read_test(entry, what)?);
        }
        Ok(Self {
            run_id,
            tree_fingerprint,
            exit_code,
            tests,
        })
    }

    /// The canonical text: sorted keys, one line, a final newline.
    #[must_use]
    pub fn to_text(&self) -> String {
        let tests: Vec<Value> = self.tests.iter().map(test_value).collect();
        let value = json!({
            "run_id": self.run_id,
            "tree_fingerprint": self.tree_fingerprint,
            "exit_code": self.exit_code,
            "tests": tests,
        });
        format!("{}\n", json::canonical(&value))
    }
}

fn read_test(test: &Map<String, Value>, what: &str) -> Result<TestOutcome, Refusal> {
    let test_id = json::required_string(test, "test_id", what)?;
    let place = format!("{what}: the test {test_id}");
    let result = TestResult::parse(&json::required_string(test, "outcome", &place)?);
    let skip_reason =
        json::optional_string(test, "skip_reason", &place)?.map(|text| SkipReason::parse(&text));
    let failure_kind =
        json::optional_string(test, "failure_kind", &place)?.map(|text| FailureKind::parse(&text));
    Ok(TestOutcome {
        test_id,
        result,
        skip_reason,
        failure_kind,
    })
}

fn test_value(test: &TestOutcome) -> Value {
    let mut object = Map::new();
    object.insert("test_id".to_string(), json!(test.test_id));
    object.insert("outcome".to_string(), json!(test.result.as_str()));
    if let Some(reason) = &test.skip_reason {
        object.insert("skip_reason".to_string(), json!(reason.as_str()));
    }
    if let Some(kind) = &test.failure_kind {
        object.insert("failure_kind".to_string(), json!(kind.as_str()));
    }
    Value::Object(object)
}
