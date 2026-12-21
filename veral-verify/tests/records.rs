//! The record formats: the run record, the lock and its row, the acceptance event and the event file, the approval record and
//! the `implements` record (R-90, R-130, R-131, R-132, R-142, R-143, R-148, R-156; S-43, S-44, S-48, S-50).
mod common;

use common::{Scratch, at_temporary_names, keys, lock_row, sample_event};
use serde_json::{Value, json};
use std::cmp::Ordering;
use veral_verify::closed::{EventKind, EvidenceKind, RedKind, SkipReason, TestResult};
use veral_verify::event::{ACCEPTANCE_EVIDENCE_KIND, ACCEPTANCE_KIND, Event, write_acceptance};
use veral_verify::links::{ApprovalRecord, ImplementsRecord};
use veral_verify::lock::{Lock, natural_cmp};
use veral_verify::record::{RunRecord, TestOutcome};

#[test]
fn run_record_holds_exactly_the_run_id_the_fingerprint_the_exit_code_and_the_neutral_outcomes() {
    let record = RunRecord {
        run_id: "run-a".to_string(),
        tree_fingerprint: "h2:tree".to_string(),
        exit_code: 101,
        tests: vec![
            TestOutcome {
                test_id: "then_1".into(),
                result: TestResult::Pass,
                skip_reason: None,
                failure_kind: None,
            },
            TestOutcome {
                test_id: "then_2".into(),
                result: TestResult::Skip,
                skip_reason: Some(SkipReason::Ignored),
                failure_kind: None,
            },
        ],
    };
    let text = record.to_text();
    assert!(
        text.ends_with('\n') && text.matches('\n').count() == 1,
        "one line"
    );
    let value: Value = serde_json::from_str(&text).expect("json");
    assert_eq!(keys(&value), ["exit_code", "run_id", "tests", "tree_fingerprint"]);
    assert_eq!(keys(&value["tests"][0]), ["outcome", "test_id"]);
    assert_eq!(keys(&value["tests"][1]), ["outcome", "skip_reason", "test_id"]);
    assert_eq!(RunRecord::read(&text).expect("read back"), record);
}

#[test]
fn r148_a_run_record_that_lacks_a_field_it_reads_is_refused() {
    let good = json!({"run_id": "run-a", "tree_fingerprint": "h2:x", "exit_code": 0,
        "tests": [{"test_id": "then_1", "outcome": "pass"}]});
    assert!(RunRecord::read(&good.to_string()).is_ok());
    for name in ["run_id", "tree_fingerprint", "exit_code", "tests"] {
        let mut value = good.clone();
        value.as_object_mut().expect("object").remove(name);
        let message = RunRecord::read(&value.to_string())
            .expect_err("refused")
            .message()
            .to_string();
        assert!(message.contains(name), "{message}");
    }
    for name in ["test_id", "outcome"] {
        let mut value = good.clone();
        value["tests"][0].as_object_mut().expect("object").remove(name);
        assert!(
            RunRecord::read(&value.to_string()).is_err(),
            "a test without `{name}` is refused"
        );
    }
    let mut value = good.clone();
    value["exit_code"] = json!("0");
    assert!(
        RunRecord::read(&value.to_string()).is_err(),
        "an exit code that is text is refused"
    );
    value = good;
    value["tests"] = json!([1]);
    assert!(RunRecord::read(&value.to_string()).is_err());
    assert!(RunRecord::read("[]").is_err() && RunRecord::read("nonsense").is_err());
}

#[test]
fn r90_a_lock_row_holds_only_what_verify_compares() {
    let value = lock_row("S-1").to_value();
    assert_eq!(
        keys(&value),
        [
            "accepted_by",
            "harness_hash",
            "red_kind",
            "requirements",
            "root_hash",
            "scenario",
            "scenario_pin",
            "spec_hash",
            "terms",
            "test_file_hash",
            "test_ids"
        ]
    );
    assert_eq!(
        value["test_ids"],
        json!(["then_1", "then_2"]),
        "the test ids are written sorted"
    );
}

#[test]
fn r90_a_lock_row_has_its_exact_canonical_line() {
    let expected = concat!(
        r#"{"accepted_by":"role-a","harness_hash":"h2:harness","red_kind":"tdd","requirements":{"R-1":"h2:req"},"#,
        r#""root_hash":"h2:root","scenario":"S-1","scenario_pin":"bbbbbbbbbbbb","spec_hash":"h2:spec","#,
        r#""terms":{"t-a":"h2:term"},"test_file_hash":"h2:file","test_ids":["then_1","then_2"]}"#,
        "\n"
    );
    assert_eq!(Lock::default().with_row(lock_row("S-1")).to_text(), expected);
}

#[test]
fn r90_a_lock_has_one_sorted_line_for_each_scenario() {
    let lock = Lock::default()
        .with_row(lock_row("S-10"))
        .with_row(lock_row("S-2"))
        .with_row(lock_row("S-1"));
    let order: Vec<&str> = lock.rows().iter().map(|row| row.scenario.as_str()).collect();
    assert_eq!(order, ["S-1", "S-2", "S-10"], "numbers compare as numbers");
    assert_eq!(lock.to_text().lines().count(), 3);
    let mut changed = lock_row("S-2");
    changed.accepted_by = "role-b".to_string();
    let replaced = lock.with_row(changed);
    assert_eq!(
        replaced.rows().len(),
        3,
        "a second row for a scenario replaces the first"
    );
    assert_eq!(replaced.row("S-2").expect("row").accepted_by, "role-b");
    assert_eq!(Lock::read(&replaced.to_text()).expect("read back"), replaced);
    assert_eq!(natural_cmp("R-2", "R-10"), Ordering::Less);
    assert_eq!(
        natural_cmp("R-02", "R-2"),
        Ordering::Less,
        "equal numbers fall back to the bytes"
    );
    assert_eq!(natural_cmp("a", "a"), Ordering::Equal);
}

#[test]
fn r148_s50_a_lock_row_that_lacks_a_field_that_the_binder_reads_is_refused() {
    let good = lock_row("S-1").to_value();
    assert!(Lock::read(&good.to_string()).is_ok());
    for name in keys(&good) {
        let mut value = good.clone();
        value.as_object_mut().expect("object").remove(&name);
        let message = Lock::read(&value.to_string())
            .expect_err("a row without a field is refused")
            .message()
            .to_string();
        assert!(message.contains(&name), "{message}");
    }
    let mut value = good.clone();
    value["requirements"] = json!({"R-1": 5});
    assert!(
        Lock::read(&value.to_string()).is_err(),
        "a hash that is not text is refused"
    );
    value = good.clone();
    value["test_ids"] = json!([1]);
    assert!(Lock::read(&value.to_string()).is_err());
    let two = format!("{good}\n{good}\n");
    assert!(
        Lock::read(&two)
            .expect_err("two rows for one scenario")
            .message()
            .contains("two rows")
    );
}

#[test]
fn a_lock_file_that_is_not_there_is_a_lock_with_no_rows_and_a_written_lock_reads_back() {
    let scratch = Scratch::new();
    let path = scratch.path().join("veral.root-a.lock");
    assert_eq!(Lock::read_file(&path).expect("no file").rows(), []);
    let lock = Lock::default().with_row(lock_row("S-1"));
    lock.write_file(&path).expect("written");
    assert_eq!(Lock::read_file(&path).expect("read"), lock);
    assert_eq!(
        scratch.files(),
        ["veral.root-a.lock"],
        "no temporary file is left"
    );
    scratch.write("veral.root-a.lock", "{\"scenario\": \"S-1\"}\n");
    assert!(
        Lock::read_file(&path).is_err(),
        "a row that lacks fields is refused in a file too"
    );
}

#[test]
fn r142_a_file_already_at_the_temporary_name_of_a_lock_is_neither_truncated_nor_removed() {
    let scratch = Scratch::new();
    let path = scratch.path().join("veral.root-a.lock");
    let planted = at_temporary_names(&path, |name| std::fs::write(name, "planted").expect("planted"));
    let written = Lock::default().with_row(lock_row("S-1")).write_file(&path);
    for name in &planted {
        assert_eq!(
            std::fs::read_to_string(name).expect("the planted file is kept"),
            "planted"
        );
    }
    let message = written.expect_err("refused").message().to_string();
    assert!(message.starts_with("lock: cannot write "), "{message}");
    assert!(!path.exists());
}

#[cfg(unix)]
#[test]
fn r142_a_link_already_at_the_temporary_name_of_a_lock_is_never_followed() {
    let scratch = Scratch::new();
    let path = scratch.path().join("veral.root-a.lock");
    let outside = scratch.write("outside.txt", "outside");
    let planted = at_temporary_names(&path, |name| {
        std::os::unix::fs::symlink(&outside, name).expect("a link");
    });
    let written = Lock::default().with_row(lock_row("S-1")).write_file(&path);
    assert_eq!(
        std::fs::read_to_string(&outside).expect("read"),
        "outside",
        "the target of a planted link was written"
    );
    assert!(written.is_err());
    assert!(
        planted.iter().all(|name| name.is_symlink()),
        "a planted link is kept"
    );
}

#[test]
fn r143_the_event_has_the_ledgers_fields_and_no_chain_field() {
    let line = sample_event().to_line().expect("a good event");
    let value: Value = serde_json::from_str(&line).expect("json");
    assert_eq!(
        keys(&value),
        [
            "accepted_by",
            "claim",
            "format_minor",
            "inputs",
            "key",
            "kind",
            "record_digests",
            "red_commit",
            "red_kind",
            "root",
            "run_ids",
            "subject"
        ],
        "none of the evidence log's chain fields (v, run, seq, prev, id, signer, sig, links, mode, ts) is written"
    );
    assert_eq!(
        keys(&value["claim"]),
        ["error_side", "evidence_kind", "property", "verdict"]
    );
    let expected = concat!(
        r#"{"accepted_by":"role-a","claim":{"error_side":"Placeholder side","evidence_kind":"executed_examples","#,
        r#""property":"Placeholder property","verdict":"pass"},"format_minor":1,"#,
        r#""inputs":{"scenario":"h2:s","test_file":"h2:f"},"#,
        r#""key":"h2:key","kind":"test_result","record_digests":["h2:red","h2:green"],"#,
        r#""red_commit":"commit-a","red_kind":"tdd","root":"root-a","run_ids":["run-red","run-green"],"subject":"S-1"}"#
    );
    assert_eq!(line, expected);
    assert_eq!(Event::read_line(&line).expect("read back"), sample_event());
}

#[test]
fn r143_the_kind_of_an_acceptance_defaults_to_test_result_and_its_evidence_kind_to_executed_examples() {
    assert_eq!(ACCEPTANCE_KIND.as_str(), "test_result");
    assert_eq!(ACCEPTANCE_EVIDENCE_KIND.as_str(), "executed_examples");
    let event = sample_event();
    assert_eq!(
        (event.kind, event.evidence_kind),
        (ACCEPTANCE_KIND, ACCEPTANCE_EVIDENCE_KIND)
    );
}

#[test]
fn r143_the_approval_is_written_when_there_is_one_and_the_lock_row_never_holds_a_commit() {
    let mut event = sample_event();
    event.approval = Some("approval-a".to_string());
    assert!(
        event
            .to_line()
            .expect("line")
            .contains("\"approval\":\"approval-a\"")
    );
    let row = lock_row("S-1").to_value().to_string();
    assert!(
        !row.contains("commit") && !row.contains("digest"),
        "the red commit and the record digests stay out of the lock row"
    );
}

#[test]
fn r156_the_evidence_kind_of_a_written_event_is_one_of_the_five() {
    for (kind, written) in [
        (EvidenceKind::Authority, "authority"),
        (EvidenceKind::DeclaredLink, "declared_link"),
        (EvidenceKind::ExecutedExamples, "executed_examples"),
        (EvidenceKind::BoundedCheck, "bounded_check"),
        (EvidenceKind::Proof, "proof"),
    ] {
        let mut event = sample_event();
        event.evidence_kind = kind;
        assert!(
            event
                .to_line()
                .expect("a known kind")
                .contains(&format!("\"evidence_kind\":\"{written}\""))
        );
    }
    let mut event = sample_event();
    event.evidence_kind = EvidenceKind::parse("tdd");
    let message = event
        .to_line()
        .expect_err("a red kind is not an evidence kind")
        .message()
        .to_string();
    assert!(message.contains("five evidence kinds"), "{message}");
    event = sample_event();
    event.kind = EventKind::parse("acceptance");
    assert!(
        event.to_line().is_err(),
        "an entry kind outside the five is not written"
    );
}

#[test]
fn r143_an_event_that_cannot_be_written_whole_is_refused() {
    let mut event = sample_event();
    event.root = None;
    assert!(event.to_line().is_err());
    event = sample_event();
    event.accepted_by = None;
    assert!(event.to_line().is_err());
    event = sample_event();
    event.red_kind = Some(RedKind::parse("future"));
    assert!(event.to_line().is_err());
    event = sample_event();
    event.key = String::new();
    assert!(event.to_line().is_err());
    for name in ["property", "verdict", "error_side"] {
        event = sample_event();
        match name {
            "property" => event.property = String::new(),
            "verdict" => event.verdict = String::new(),
            _ => event.error_side = String::new(),
        }
        let message = event
            .to_line()
            .expect_err("an empty claim field is refused")
            .message()
            .to_string();
        assert!(message.contains(name), "{message}");
    }
}

#[test]
fn r8_r99_an_event_with_no_record_digest_or_an_empty_accepted_by_is_refused() {
    let mut event = sample_event();
    event.record_digests.clear();
    let message = event
        .to_line()
        .expect_err("an acceptance holds the digest of its green record")
        .message()
        .to_string();
    // the words of this refusal only: the one for the run ids names a record digest too
    assert!(
        message.contains("at least the one of its green record"),
        "{message}"
    );
    event = sample_event();
    event.accepted_by = Some(String::new());
    let message = event.to_line().expect_err("an empty name").message().to_string();
    assert!(message.contains("accepted_by"), "{message}");
}

#[test]
fn r209_an_event_with_no_run_ids_or_not_one_for_each_record_is_never_written() {
    let digests = sample_event().record_digests.len();
    for run_ids in [
        Vec::new(),
        vec![String::new(); digests],
        vec!["run-a".to_string(); digests + 1],
    ] {
        let mut event = sample_event();
        event.run_ids = run_ids;
        let message = event.to_line().expect_err("refused").message().to_string();
        assert!(message.contains("`run_ids`"), "{message}");
    }
}

#[test]
fn r148_r143_an_event_line_that_lacks_a_field_is_refused_and_an_unknown_value_is_kept() {
    let good: Value = serde_json::from_str(&sample_event().to_line().expect("line")).expect("json");
    for name in ["kind", "key", "subject", "inputs", "claim"] {
        let mut value = good.clone();
        value.as_object_mut().expect("object").remove(name);
        assert!(
            Event::read_line(&value.to_string()).is_err(),
            "an event without `{name}` is refused"
        );
    }
    for name in ["property", "evidence_kind", "verdict", "error_side"] {
        let mut value = good.clone();
        value["claim"].as_object_mut().expect("object").remove(name);
        assert!(
            Event::read_line(&value.to_string()).is_err(),
            "a claim without `{name}` is refused"
        );
    }
    let mut value = good.clone();
    value["claim"]["evidence_kind"] = json!("future-kind");
    value["kind"] = json!("future-entry");
    let read = Event::read_line(&value.to_string()).expect("unknown values are kept on read");
    assert_eq!(read.evidence_kind.as_str(), "future-kind");
    assert_eq!(read.kind.as_str(), "future-entry");
    assert_eq!(
        Event::read_all(&format!("{good}\n\n{good}\n"))
            .expect("all")
            .len(),
        2
    );
    assert!(Event::read_all(&format!("{good}\n{{}}\n")).is_err());
}

#[test]
fn r142_the_event_is_appended_first_and_then_the_lock_row_is_rewritten() {
    let scratch = Scratch::new();
    let events = scratch.path().join("veral.root-a.events");
    let lock = scratch.path().join("veral.root-a.lock");
    write_acceptance(&events, &lock, &sample_event(), lock_row("S-1")).expect("first acceptance");
    let first = std::fs::read_to_string(&events).expect("events");
    assert_eq!(first.lines().count(), 1);
    assert_eq!(Lock::read_file(&lock).expect("lock").rows().len(), 1);

    let mut second = sample_event();
    second.subject = "S-2".to_string();
    write_acceptance(&events, &lock, &second, lock_row("S-2")).expect("second acceptance");
    let after = std::fs::read_to_string(&events).expect("events");
    assert!(after.starts_with(&first), "an earlier line is never changed");
    assert_eq!(after.lines().count(), 2);
    assert_eq!(Lock::read_file(&lock).expect("lock").rows().len(), 2);

    // The event goes first: when it cannot be appended, the lock row is not written (the lock is not rewritten either).
    let lock_before = std::fs::read_to_string(&lock).expect("lock");
    let missing_folder = scratch.path().join("missing").join("veral.events");
    let result = write_acceptance(&missing_folder, &lock, &sample_event(), lock_row("S-3"));
    assert!(result.is_err(), "the event cannot be appended");
    assert_eq!(
        std::fs::read_to_string(&lock).expect("lock"),
        lock_before,
        "the lock row waits for the event"
    );
    assert_eq!(Lock::read_file(&lock).expect("lock").rows().len(), 2);
}

#[test]
fn r142_a_bad_event_or_an_unreadable_lock_changes_no_file() {
    let scratch = Scratch::new();
    let events = scratch.path().join("veral.root-a.events");
    let lock = scratch.path().join("veral.root-a.lock");
    let mut bad = sample_event();
    bad.evidence_kind = EvidenceKind::parse("other");
    assert!(write_acceptance(&events, &lock, &bad, lock_row("S-1")).is_err());
    assert!(scratch.files().is_empty(), "a refused event writes nothing");
    scratch.write("veral.root-a.lock", "not json\n");
    assert!(write_acceptance(&events, &lock, &sample_event(), lock_row("S-1")).is_err());
    assert_eq!(
        scratch.files(),
        ["veral.root-a.lock"],
        "a lock that cannot be read stops the acceptance before the event"
    );
}

#[test]
fn r131_an_approval_is_read_from_its_own_record() {
    let record =
        ApprovalRecord::read(r#"{"of":"R-1","pin":"aaaaaaaaaaaa","by":"person-a","at":"Placeholder time"}"#)
            .expect("a good record");
    assert_eq!(
        (
            record.of.as_str(),
            record.pin.as_str(),
            record.by.as_str(),
            record.at.as_str()
        ),
        ("R-1", "aaaaaaaaaaaa", "person-a", "Placeholder time")
    );
    // The half of R-131 that says the binder never reads an approval from a Requirement field has nothing to test yet: nothing in
    // the binder joins a Requirement and an approval record (stage D2 reads approvals). It is listed as open
    // (a test that cannot fail was removed, not kept).
    assert!(
        ApprovalRecord::read(r#"{"of":"R-1","pin":"aaaaaaaaaaaa","at":"Placeholder time"}"#).is_err(),
        "a record without `by` is refused"
    );
}

#[test]
fn r132_s44_an_approval_record_that_lacks_one_of_its_fields_is_refused() {
    let good = json!({"of": "R-1", "pin": "aaaaaaaaaaaa", "by": "person-a", "at": "Placeholder time"});
    for name in ["of", "pin", "by", "at"] {
        let mut value = good.clone();
        value.as_object_mut().expect("object").remove(name);
        let message = ApprovalRecord::read(&value.to_string())
            .expect_err("refused")
            .message()
            .to_string();
        assert!(message.contains(name), "{message}");
        let mut empty = good.clone();
        empty[name] = json!("");
        assert!(
            ApprovalRecord::read(&empty.to_string()).is_err(),
            "an empty `{name}` is refused"
        );
    }
    assert!(ApprovalRecord::read("[]").is_err());
}

#[test]
fn r130_s43_implements_is_its_own_record_of_a_requirement_a_root_and_a_function() {
    let record = ImplementsRecord {
        of: "R-1".into(),
        root: "root-a".into(),
        function: "module::function_a".into(),
    };
    let text = record.to_text();
    assert_eq!(
        text,
        "{\"function\":\"module::function_a\",\"of\":\"R-1\",\"root\":\"root-a\"}\n"
    );
    assert_eq!(ImplementsRecord::read(&text).expect("read back"), record);
    for name in ["of", "root", "function"] {
        let mut value: Value = serde_json::from_str(&text).expect("json");
        value.as_object_mut().expect("object").remove(name);
        assert!(
            ImplementsRecord::read(&value.to_string()).is_err(),
            "a record without `{name}` is refused"
        );
    }
}
