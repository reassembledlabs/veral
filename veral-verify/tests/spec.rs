//! Reading `spec.json` (R-145, R-146, R-147, R-155, R-120, R-148; scenarios S-49, S-39, S-50 as far as reading goes).
mod common;

use common::spec_value;
use serde_json::{Value, json};
use veral_verify::closed::{HoleReason, RedKind, SkipReason};
use veral_verify::lock::Lock;
use veral_verify::record::RunRecord;
use veral_verify::spec::SpecJson;

fn read(value: &Value) -> Result<SpecJson, veral_verify::refusal::Refusal> {
    SpecJson::read(&value.to_string())
}

fn refused(value: &Value) -> String {
    read(value)
        .expect_err("the spec.json is refused")
        .message()
        .to_string()
}

#[test]
fn r145_the_known_format_and_hash_scheme_are_read() {
    let spec = read(&spec_value()).expect("a good spec.json is read");
    assert_eq!(spec.items.len(), 2);
    assert_eq!(
        spec.item("Requirement", "R-1")
            .and_then(|item| item.first("waiver")),
        Some("Placeholder line A")
    );
    assert_eq!(
        spec.item("Scenario", "S-1")
            .expect("the scenario")
            .values("verifies")
            .collect::<Vec<_>>(),
        ["R-1"]
    );
}

#[test]
fn r145_s49_an_unknown_format_major_is_refused() {
    for format in [
        "veral-spec/2",
        "veral-spec/0",
        "veral-spec/x",
        "veral-spec/",
        "other/1",
        "veral-spec/1.1",
    ] {
        let mut value = spec_value();
        value["format"] = json!(format);
        assert!(
            refused(&value).contains("format major"),
            "the format `{format}` is refused on its major"
        );
    }
}

#[test]
fn r145_s49_an_unknown_hash_scheme_is_refused() {
    for scheme in ["h1", "h3", "H2", "sha256"] {
        let mut value = spec_value();
        value["hash_scheme"] = json!(scheme);
        assert!(
            refused(&value).contains("hash_scheme"),
            "the scheme `{scheme}` is refused"
        );
    }
}

#[test]
fn r155_s49_the_gate_is_on_format_and_hash_scheme_only() {
    let mut value = spec_value();
    value["produced_by"] = json!({"tool": "other-tool", "version": "99.0.0"});
    value["digest"] = json!("h2:changed");
    value["schema_hash"] = json!("h2:changed");
    assert!(
        read(&value).is_ok(),
        "an unknown produced_by and a changed digest do not stop the read"
    );
    let mut bare = spec_value();
    let object = bare.as_object_mut().expect("an object");
    for name in [
        "produced_by",
        "digest",
        "schema_hash",
        "spec",
        "links",
        "checked",
        "not_checked",
        "map",
    ] {
        object.remove(name);
    }
    assert!(
        read(&bare).is_ok(),
        "nothing but format, hash_scheme and items is needed"
    );
}

#[test]
fn r147_a_changed_digest_never_stops_the_read() {
    let mut first = spec_value();
    let mut second = spec_value();
    first["digest"] = json!("h2:one");
    second["digest"] = json!("h2:two");
    assert_eq!(read(&first).expect("first"), read(&second).expect("second"));
}

#[test]
fn r146_s49_a_missing_or_unknown_format_minor_is_read() {
    assert_eq!(read(&spec_value()).expect("none").format_minor, None);
    for (written, wanted) in [
        (json!(0), Some(0)),
        (json!(99), Some(99)),
        (json!("x"), None),
        (json!(-1), None),
        (json!(1.5), None),
    ] {
        let mut value = spec_value();
        value["format_minor"] = written;
        assert_eq!(
            read(&value)
                .expect("a format_minor is never refused")
                .format_minor,
            wanted
        );
    }
}

#[test]
fn r148_s50_a_spec_json_without_the_class_scenario_or_requirement_is_refused() {
    for class in ["Scenario", "Requirement"] {
        let mut value = spec_value();
        let items = value["items"].as_array_mut().expect("items");
        items.retain(|item| item["class"] != class);
        assert!(refused(&value).contains(&format!("lacks the class `{class}`")));
    }
}

#[test]
fn r148_a_requirement_without_status_and_a_scenario_without_verifies_are_refused() {
    let mut value = spec_value();
    value["items"][0]["fields"] = json!([["uses", "t-a"]]);
    assert!(refused(&value).contains("lacks the field `status`"));
    let mut value = spec_value();
    value["items"][1]["fields"] = json!([["when", "Placeholder line B"]]);
    assert!(refused(&value).contains("lacks the field `verifies`"));
}

#[test]
fn r148_a_missing_waiver_is_not_a_fault() {
    let mut value = spec_value();
    value["items"][0]["fields"] = json!([["status", "draft"]]);
    assert!(
        read(&value)
            .expect("a requirement may have no waiver")
            .item("Requirement", "R-1")
            .is_some()
    );
}

#[test]
fn r148_every_missing_or_misshapen_part_of_the_envelope_and_items_is_refused() {
    for name in ["format", "hash_scheme", "items"] {
        let mut value = spec_value();
        value.as_object_mut().expect("an object").remove(name);
        assert!(
            refused(&value).contains(name),
            "a spec.json without `{name}` is refused"
        );
    }
    for name in ["class", "id", "hash", "fields"] {
        let mut value = spec_value();
        value["items"][0].as_object_mut().expect("an item").remove(name);
        assert!(
            refused(&value).contains(name),
            "an item without `{name}` is refused"
        );
    }
    let mut value = spec_value();
    value["items"] = json!("none");
    assert!(refused(&value).contains("not a list"));
    value["items"] = json!([1]);
    assert!(refused(&value).contains("not an object"));
    let mut value = spec_value();
    value["items"][0]["fields"] = json!([["status"]]);
    assert!(refused(&value).contains("[name, value] pair") || refused(&value).contains("two strings"));
    value["items"][0]["fields"] = json!(["status"]);
    assert!(refused(&value).contains("[name, value] pair"));
    value["items"][0]["fields"] = json!([["status", 1]]);
    assert!(refused(&value).contains("two strings"));
    assert!(SpecJson::read("not json").is_err());
    assert!(SpecJson::read("[]").is_err());
}

#[test]
fn item_pin_is_the_first_twelve_hex_digits_of_the_hash() {
    let mut value = spec_value();
    value["items"][0]["hash"] = json!("h2:0123456789abcdef0123");
    let spec = read(&value).expect("read");
    assert_eq!(
        spec.item("Requirement", "R-1").expect("item").pin(),
        "0123456789ab"
    );
}

#[test]
fn r120_s39_an_unknown_value_in_a_closed_list_is_kept_and_never_refused() {
    let reason = HoleReason::parse("future-reason");
    assert_eq!((reason.is_known(), reason.as_str()), (false, "future-reason"));
    assert!(HoleReason::parse("harness-changed").is_known());
    let skip = SkipReason::parse("future-skip");
    assert_eq!((skip.is_known(), skip.as_str()), (false, "future-skip"));
    assert_eq!(
        RedKind::parse("future-kind"),
        RedKind::Unknown("future-kind".to_string())
    );

    let mut row = common::lock_row("S-1").to_value();
    row["red_kind"] = json!("future-kind");
    let lock = Lock::read(&row.to_string()).expect("a lock with an unknown red kind is read");
    assert_eq!(lock.rows()[0].red_kind.as_str(), "future-kind");
    assert!(
        lock.to_text().contains("\"red_kind\":\"future-kind\""),
        "the unknown value is written back as it was read"
    );

    let record = json!({"run_id": "run-a", "tree_fingerprint": "h2:x", "exit_code": 0, "tests": [
        {"test_id": "then_1", "outcome": "skip", "skip_reason": "future-skip"},
        {"test_id": "then_2", "outcome": "future-outcome", "failure_kind": "future-failure"}]});
    let read = RunRecord::read(&record.to_string()).expect("a run record with unknown values is read");
    assert_eq!(
        read.tests[0].skip_reason.as_ref().map(SkipReason::as_str),
        Some("future-skip")
    );
    assert_eq!(read.tests[1].result.as_str(), "future-outcome");
    assert!(read.to_text().contains("future-skip"));
}

#[test]
fn r120_every_known_name_of_each_closed_list_reads_back_as_itself() {
    for name in [
        "no-file",
        "unaccepted",
        "stub",
        "stale-scenario",
        "stale-requirement",
        "judge-changed",
        "harness-changed",
        "failing",
        "skipped",
        "not-run",
        "undecided",
        "unproven",
    ] {
        let reason = HoleReason::parse(name);
        assert!(reason.is_known(), "{name} is a known hole reason");
        assert_eq!(reason.as_str(), name);
    }
    for name in [
        "runner-skip",
        "ignored",
        "disabled",
        "filtered",
        "expected-to-fail",
    ] {
        assert!(
            SkipReason::parse(name).is_known(),
            "{name} is a known skip reason"
        );
    }
    for name in ["tdd", "demo", "mutant", "none"] {
        assert!(RedKind::parse(name).is_known(), "{name} is a known red kind");
    }
}
