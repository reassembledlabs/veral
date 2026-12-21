//! The lock (`veral.<root>.lock`): one file for each root, one line for each accepted scenario, sorted by scenario id.
//!
//! A row holds only what `verify` compares (R-90): the scenario pin, the item hashes of the requirements the scenario
//! verifies, the item hashes of the Terms those requirements use (one hop), the test file hash, the harness hash, the
//! `Root` and `Spec` item hashes of the config (R-139), the exact set of test ids, the red kind and `accepted_by`. It holds no
//! run record digest, no per-test red kind, no commit id, no timestamp.

use crate::closed::RedKind;
use crate::fsw::replace;
use crate::json;
use crate::refusal::Refusal;
use serde_json::{Value, json};
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::path::Path;

/// One row of a lock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockRow {
    /// The scenario id, such as `S-1`.
    pub scenario: String,
    /// The first 12 hex digits of the scenario's item hash.
    pub scenario_pin: String,
    /// The item hash of each requirement the scenario verifies, by requirement id.
    pub requirements: BTreeMap<String, String>,
    /// The item hash of each Term those requirements use, by term id (one hop).
    pub terms: BTreeMap<String, String>,
    /// The hash of the scenario's test file.
    pub test_file_hash: String,
    /// The hash of the root's harness.
    pub harness_hash: String,
    /// The item hash of the `Root` of the config.
    pub root_hash: String,
    /// The item hash of the `Spec` of the config.
    pub spec_hash: String,
    /// The exact set of test ids; written sorted.
    pub test_ids: Vec<String>,
    /// The red kind; an unknown one is kept.
    pub red_kind: RedKind,
    /// Who accepted the scenario.
    pub accepted_by: String,
}

impl LockRow {
    /// The row as a JSON value.
    #[must_use]
    pub fn to_value(&self) -> Value {
        let mut test_ids = self.test_ids.clone();
        test_ids.sort();
        json!({
            "scenario": self.scenario,
            "scenario_pin": self.scenario_pin,
            "requirements": json::object_of(&self.requirements),
            "terms": json::object_of(&self.terms),
            "test_file_hash": self.test_file_hash,
            "harness_hash": self.harness_hash,
            "root_hash": self.root_hash,
            "spec_hash": self.spec_hash,
            "test_ids": test_ids,
            "red_kind": self.red_kind.as_str(),
            "accepted_by": self.accepted_by,
        })
    }

    /// Reads one row: every field that `verify` compares must be there (R-148).
    pub fn read(text: &str) -> Result<Self, Refusal> {
        let what = "lock row";
        let object = json::parse_object(text, what)?;
        let scenario = json::required_string(&object, "scenario", what)?;
        let place = format!("lock row of {scenario}");
        let test_ids = json::strings(
            json::required_array(&object, "test_ids", &place)?,
            "test_ids",
            &place,
        )?;
        Ok(Self {
            scenario_pin: json::required_string(&object, "scenario_pin", &place)?,
            requirements: json::string_map(
                json::required_object(&object, "requirements", &place)?,
                "requirements",
                &place,
            )?,
            terms: json::string_map(json::required_object(&object, "terms", &place)?, "terms", &place)?,
            test_file_hash: json::required_string(&object, "test_file_hash", &place)?,
            harness_hash: json::required_string(&object, "harness_hash", &place)?,
            root_hash: json::required_string(&object, "root_hash", &place)?,
            spec_hash: json::required_string(&object, "spec_hash", &place)?,
            red_kind: RedKind::parse(&json::required_string(&object, "red_kind", &place)?),
            accepted_by: json::required_string(&object, "accepted_by", &place)?,
            test_ids,
            scenario,
        })
    }
}

/// A lock: its rows, one for each scenario, sorted by scenario id.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Lock {
    rows: Vec<LockRow>,
}

impl Lock {
    /// Reads the text of a lock: one row on each line. Two rows for one scenario are refused.
    pub fn read(text: &str) -> Result<Self, Refusal> {
        let mut rows: Vec<LockRow> = Vec::new();
        for line in text.lines().filter(|line| !line.trim().is_empty()) {
            let row = LockRow::read(line)?;
            if rows.iter().any(|each| each.scenario == row.scenario) {
                return Err(Refusal::new(format!(
                    "lock: two rows for the scenario {}",
                    row.scenario
                )));
            }
            rows.push(row);
        }
        rows.sort_by(|left, right| natural_cmp(&left.scenario, &right.scenario));
        Ok(Self { rows })
    }

    /// Reads a lock file; a file that is not there is a lock with no rows.
    pub fn read_file(path: &Path) -> Result<Self, Refusal> {
        match std::fs::read_to_string(path) {
            Ok(text) => Self::read(&text),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(Refusal::new(format!(
                "lock: cannot read {}: {error}",
                path.display()
            ))),
        }
    }

    /// The rows, sorted by scenario id.
    #[must_use]
    pub fn rows(&self) -> &[LockRow] {
        &self.rows
    }

    /// The row of a scenario.
    #[must_use]
    pub fn row(&self, scenario: &str) -> Option<&LockRow> {
        self.rows.iter().find(|row| row.scenario == scenario)
    }

    /// A lock with this row in place of any row of the same scenario.
    #[must_use]
    pub fn with_row(&self, mut row: LockRow) -> Self {
        row.test_ids.sort();
        let mut rows: Vec<LockRow> = self
            .rows
            .iter()
            .filter(|each| each.scenario != row.scenario)
            .cloned()
            .collect();
        rows.push(row);
        rows.sort_by(|left, right| natural_cmp(&left.scenario, &right.scenario));
        Self { rows }
    }

    /// The text of the lock: one canonical line for each row, in order.
    #[must_use]
    pub fn to_text(&self) -> String {
        let mut text = String::new();
        for row in &self.rows {
            text.push_str(&json::canonical(&row.to_value()));
            text.push('\n');
        }
        text
    }

    /// Writes the lock whole, as `fsw::replace` writes a file.
    pub fn write_file(&self, path: &Path) -> Result<(), Refusal> {
        replace(path, self.to_text().as_bytes())
            .map_err(|refusal| Refusal::new(format!("lock: {}", refusal.message())))
    }
}

/// The order of ids in this tool: runs of digits compare as numbers (`S-2` before `S-10`), the rest by bytes.
#[must_use]
pub fn natural_cmp(left: &str, right: &str) -> Ordering {
    let (left_parts, right_parts) = (runs(left), runs(right));
    for (one, other) in left_parts.iter().zip(&right_parts) {
        let order = match (one.0, other.0) {
            (true, true) => {
                let (one, other) = (one.1.trim_start_matches('0'), other.1.trim_start_matches('0'));
                one.len().cmp(&other.len()).then_with(|| one.cmp(other))
            }
            _ => one.1.as_bytes().cmp(other.1.as_bytes()),
        };
        if order != Ordering::Equal {
            return order;
        }
    }
    left_parts
        .len()
        .cmp(&right_parts.len())
        .then_with(|| left.cmp(right))
}

/// The text cut into runs, each marked with whether it is made of digits.
fn runs(text: &str) -> Vec<(bool, &str)> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut digits = None;
    for (index, character) in text.char_indices() {
        let is_digit = character.is_ascii_digit();
        if digits.is_some_and(|before| before != is_digit) {
            parts.push((digits.unwrap_or(false), &text[start..index]));
            start = index;
        }
        digits = Some(is_digit);
    }
    if let Some(last) = digits {
        parts.push((last, &text[start..]));
    }
    parts
}
