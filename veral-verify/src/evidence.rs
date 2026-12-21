//! What `accept` writes and `verify` checks it against: the hashes of one scenario's requirements and Terms (one hop), the
//! inputs and the key of the acceptance event, and the test that a lock row is backed by its latest event (R-126, R-128, R-143).

use crate::event::{
    ACCEPTANCE_ERROR_SIDE, ACCEPTANCE_EVIDENCE_KIND, ACCEPTANCE_KIND, ACCEPTANCE_PROPERTY,
    ACCEPTANCE_VERDICT, ACTION_TOOL, Event,
};
use crate::hash::h2;
use crate::json::{canonical, object_of};
use crate::lock::LockRow;
use crate::refusal::Refusal;
use crate::spec::{Item, SpecJson};
use serde_json::json;
use std::collections::BTreeMap;

/// The item hash of each requirement that a scenario verifies and of each Term those requirements name as `system` or `uses`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Hashes {
    pub requirements: BTreeMap<String, String>,
    pub terms: BTreeMap<String, String>,
}

/// The hashes now. With `strict` a requirement or a Term that the spec lacks is a refusal; without it, it is left out.
pub(crate) fn hashes_of(compiled: &SpecJson, scenario: &Item, strict: bool) -> Result<Hashes, Refusal> {
    let mut hashes = Hashes::default();
    for id in scenario.values("verifies") {
        let Some(requirement) = compiled.item("Requirement", id) else {
            if strict {
                return Err(Refusal::new(format!(
                    "accept: the scenario {} verifies {id}, which is not a Requirement of the spec",
                    scenario.id
                )));
            }
            continue;
        };
        hashes
            .requirements
            .insert(id.to_string(), requirement.hash.clone());
        for name in requirement.values("system").chain(requirement.values("uses")) {
            match compiled.item("Term", name) {
                Some(term) => {
                    hashes.terms.insert(name.to_string(), term.hash.clone());
                }
                None if strict => {
                    return Err(Refusal::new(format!(
                        "accept: the requirement {id} names the Term `{name}`, which is not in the spec"
                    )));
                }
                None => {}
            }
        }
    }
    Ok(hashes)
}

/// The hash of the canonical text of a map (the `requirements` and `terms` inputs of the event).
pub(crate) fn digest_map(map: &BTreeMap<String, String>) -> String {
    h2(canonical(&object_of(map)).as_bytes())
}

/// The hash of the canonical text of the sorted test ids (the `test_ids` input of the event).
pub(crate) fn digest_ids(ids: &[String]) -> String {
    let mut sorted = ids.to_vec();
    sorted.sort();
    h2(canonical(&json!(sorted)).as_bytes())
}

/// The inputs of the acceptance event of a row, by role.
fn inputs_of(row: &LockRow, scenario_hash: &str, tree: &str) -> BTreeMap<String, String> {
    [
        ("harness", row.harness_hash.clone()),
        ("requirements", digest_map(&row.requirements)),
        ("root", row.root_hash.clone()),
        ("scenario", scenario_hash.to_string()),
        ("spec", row.spec_hash.clone()),
        ("terms", digest_map(&row.terms)),
        ("test_file", row.test_file_hash.clone()),
        ("test_ids", digest_ids(&row.test_ids)),
        ("tree", tree.to_string()),
    ]
    .into_iter()
    .map(|(role, hash)| (role.to_string(), hash))
    .collect()
}

/// What an acceptance event holds besides its row.
pub(crate) struct Extras<'a> {
    pub root: &'a str,
    pub scenario_hash: &'a str,
    pub tree: &'a str,
    /// The records that were used, the red one first: the run id and the digest of each.
    pub records: Vec<(String, String)>,
    pub red_commit: Option<&'a str>,
    pub approval: Option<&'a str>,
}

/// The acceptance event of a row (R-143; the fixed values are in `FORMATS.md`, section 5).
pub(crate) fn acceptance_event(row: &LockRow, extras: &Extras<'_>) -> Event {
    let inputs = inputs_of(row, extras.scenario_hash, extras.tree);
    let key = h2(canonical(&json!({"hash_scheme": "h2", "inputs": inputs, "tool": ACTION_TOOL})).as_bytes());
    Event {
        kind: ACCEPTANCE_KIND,
        key,
        subject: row.scenario.clone(),
        inputs,
        property: ACCEPTANCE_PROPERTY.to_string(),
        evidence_kind: ACCEPTANCE_EVIDENCE_KIND,
        verdict: ACCEPTANCE_VERDICT.to_string(),
        error_side: ACCEPTANCE_ERROR_SIDE.to_string(),
        root: Some(extras.root.to_string()),
        red_kind: Some(row.red_kind.clone()),
        accepted_by: Some(row.accepted_by.clone()),
        approval: extras.approval.map(str::to_string),
        red_commit: extras.red_commit.map(str::to_string),
        record_digests: extras.records.iter().map(|(_, digest)| digest.clone()).collect(),
        run_ids: extras.records.iter().map(|(run_id, _)| run_id.clone()).collect(),
    }
}

/// Whether the latest event of a scenario in a root backs the row: every value that the row holds is the one that the event's
/// inputs hold (R-126, R-128). A row that was edited by hand, or written without an accept, is not backed; nor is a row with no test
/// id, which an accept never writes.
pub(crate) fn backs(row: &LockRow, root: &str, events: &[Event]) -> bool {
    let Some(event) = events
        .iter()
        .rev()
        .find(|event| event.subject == row.scenario && event.root.as_deref() == Some(root))
    else {
        return false;
    };
    let same = |role: &str, value: &str| event.inputs.get(role).is_some_and(|found| found == value);
    let pin_matches = event.inputs.get("scenario").is_some_and(|hash| {
        hash.strip_prefix("h2:")
            .unwrap_or(hash)
            .starts_with(&row.scenario_pin)
    });
    pin_matches
        && same("test_file", &row.test_file_hash)
        && same("harness", &row.harness_hash)
        && same("root", &row.root_hash)
        && same("spec", &row.spec_hash)
        && same("requirements", &digest_map(&row.requirements))
        && same("terms", &digest_map(&row.terms))
        && same("test_ids", &digest_ids(&row.test_ids))
        && event.red_kind.as_ref() == Some(&row.red_kind)
        && event.accepted_by.as_deref() == Some(row.accepted_by.as_str())
        && !row.test_ids.is_empty()
}
