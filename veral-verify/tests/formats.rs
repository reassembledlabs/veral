//! `FORMATS.md` against the code: every example in a block marked `example <name>` is what the code writes (or reads), so a
//! second reader can rebuild the bytes from the document, and the document cannot drift from the code.
mod common;

use common::{Scratch, lock_row, sample_event};
use serde_json::json;
use std::path::Path;
use veral_verify::closed::{SkipReason, TestResult};
use veral_verify::config::RootDecl;
use veral_verify::fingerprint::{Outside, fingerprint, ignore_line};
use veral_verify::hash::h2;
use veral_verify::json::canonical;
use veral_verify::links::{ApprovalRecord, ImplementsRecord};
use veral_verify::lock::{Lock, LockRow};
use veral_verify::record::{RunRecord, TestOutcome};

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

fn root(tree: &[&str], ignore: &[&str], results: &[&str]) -> RootDecl {
    let own = |list: &[&str]| list.iter().map(ToString::to_string).collect::<Vec<_>>();
    RootDecl {
        id: "root-a".to_string(),
        spec: "spec-a".to_string(),
        language: "rust".to_string(),
        origin: "new".to_string(),
        scenarios: "tests/scenarios".to_string(),
        tree: own(tree),
        ignore: own(ignore),
        harness: Vec::new(),
        results: own(results),
        hash: "h2:root".to_string(),
    }
}

#[test]
fn the_hash_of_no_bytes_and_the_escapes_of_canonical_json_are_as_the_document_says() {
    let empty = "h2:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
    assert_eq!(h2(b""), empty);
    assert!(DOCUMENT.contains(empty));
    let text = "q\" b\\ s/ \u{8}\u{c}\n\r\t \u{1f} \u{e9}";
    assert_eq!(
        canonical(&json!({"b": text, "a": [2, 1]})),
        "{\"a\":[2,1],\"b\":\"q\\\" b\\\\ s/ \\b\\f\\n\\r\\t \\u001f \u{e9}\"}"
    );
}

#[test]
fn the_fingerprint_of_the_worked_example_is_the_one_in_the_document() {
    let scratch = Scratch::new();
    scratch.write("a.txt", "x");
    scratch.write("dir/b.txt", "y");
    #[cfg(unix)]
    std::os::unix::fs::symlink("a.txt", scratch.path().join("l")).expect("a link in a test folder");
    let outside = Outside {
        record_folder: Path::new("/nowhere/records"),
    };
    let taken = fingerprint(scratch.path(), &root(&["."], &[], &["t"]), outside).expect("fingerprint");
    assert_eq!(taken.value, example("fingerprint"));
    let pre_image = example("fingerprint-pre-image")
        .replace("\\0", "\0")
        .replace("\\n", "\n");
    assert_eq!(h2(pre_image.as_bytes()), example("fingerprint"));
    assert_eq!(
        (h2(b"x"), h2(b"y"), h2(b"link:a.txt")),
        (
            "h2:2d711642b726b04401627ca9fbac32f5c8530fb1903cc4db02258717921a4881".to_string(),
            "h2:a1fce4363854ff888cff4b8e7875d600c2682390412a8cf79b37d0b11148b0fa".to_string(),
            "h2:b3d104dc10291f72a2cc7e02f426b364fec5f654734c594340dc3523f0e89e3b".to_string()
        ),
        "the file hashes that the text of the document gives"
    );
}

#[test]
fn the_ignore_line_of_the_document_is_the_order_the_code_prints() {
    let scratch = Scratch::new();
    scratch.write("src/a.txt", "Placeholder line A");
    let outside = Outside {
        record_folder: &scratch.path().join("records"),
    };
    let declared = root(&["."], &["target", "src/b.txt"], &["target/out.xml"]);
    let taken = fingerprint(scratch.path(), &declared, outside).expect("fingerprint");
    assert_eq!(ignore_line("root-a", &taken.ignore_list), example("ignore-line"));
}

#[test]
fn the_run_record_of_the_document_is_what_the_code_writes() {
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
    assert_eq!(record.to_text(), format!("{}\n", example("run-record")));
    assert_eq!(RunRecord::read(&example("run-record")).expect("read"), record);
}

#[test]
fn the_lock_row_of_the_document_is_what_the_code_writes() {
    let lock = Lock::default().with_row(lock_row("S-1"));
    assert_eq!(lock.to_text(), format!("{}\n", example("lock-row")));
    let mut sorted = lock_row("S-1");
    sorted.test_ids.sort();
    assert_eq!(LockRow::read(&example("lock-row")).expect("read"), sorted);
}

#[test]
fn the_event_line_of_the_document_is_what_the_code_writes() {
    assert_eq!(sample_event().to_line().expect("line"), example("event-line"));
}

#[test]
fn the_approval_and_implements_records_of_the_document_are_read_and_written_as_it_says() {
    let approval = ApprovalRecord::read(&example("approval")).expect("approval");
    assert_eq!(
        (
            approval.of.as_str(),
            approval.pin.as_str(),
            approval.by.as_str(),
            approval.at.as_str()
        ),
        ("R-1", "aaaaaaaaaaaa", "person-a", "Placeholder time")
    );
    let record = ImplementsRecord {
        of: "R-1".into(),
        root: "root-a".into(),
        function: "module::function_a".into(),
    };
    assert_eq!(record.to_text(), format!("{}\n", example("implements")));
}
