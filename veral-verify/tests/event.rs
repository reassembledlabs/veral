//! The event line has the fields of an evidence log entry (R-143; scenario S-48).
mod common;

use common::{keys, sample_event};
use serde_json::Value;

#[test]
fn r143_subject_and_inputs_are_at_the_top_and_the_claim_holds_property_evidence_kind_verdict_and_error_side()
{
    let line = sample_event().to_line().expect("a good event");
    let value: Value = serde_json::from_str(&line).expect("json");
    let top = keys(&value);
    for name in ["kind", "key", "subject", "inputs", "claim"] {
        assert!(
            top.contains(&name.to_string()),
            "the line has `{name}` at the top: {top:?}"
        );
    }
    assert_eq!(
        keys(&value["claim"]),
        ["error_side", "evidence_kind", "property", "verdict"]
    );
}
