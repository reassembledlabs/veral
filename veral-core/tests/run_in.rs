//! `veral_core::run_in`: the commands run with a working folder passed as an argument, and the rule that every input of `veral emit`
//! lies inside the working folder (O22) is checked against that folder, not against the folder of the process. Placeholder
//! text only.
use std::path::{Path, PathBuf};

const SCHEMA: &str = "class Thing\n    id    identifier\n    note  text\n";
const DATA: &str = "Thing a\n    note  Placeholder line A\n";

/// A new folder under the system temporary folder, named for this process and the test.
fn folder(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("veral-run-in-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).expect("the folder is made");
    path.canonicalize().expect("a real path")
}

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(ToString::to_string).collect()
}

fn run_in(working: &Path, list: &[&str]) -> (u8, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = veral_core::run_in(working, &words(list), &mut out, &mut err);
    (
        code,
        String::from_utf8_lossy(&out).to_string(),
        String::from_utf8_lossy(&err).to_string(),
    )
}

#[test]
fn o22_run_in_checks_the_inputs_against_the_given_folder_and_leaves_the_process_folder_alone() {
    let before = std::env::current_dir().expect("the process folder");
    let inside = folder("inside");
    std::fs::write(inside.join("schema.veral"), SCHEMA).expect("schema");
    std::fs::write(inside.join("data.veral"), DATA).expect("data");
    let (code, out, err) = run_in(
        &inside,
        &["emit", "schema.veral", "data.veral", "--out", "out.json"],
    );
    assert_eq!(code, 0, "{out} {err}");
    let emitted = std::fs::read_to_string(inside.join("out.json")).expect("the file is in the given folder");
    assert!(
        emitted.contains("data.veral") && !emitted.contains(&inside.display().to_string()),
        "the output names the file relative to the given folder: {emitted}"
    );

    let other = folder("other");
    let elsewhere = other.join("more.veral");
    std::fs::write(&elsewhere, DATA).expect("data");
    let (code, out, err) = run_in(
        &inside,
        &[
            "emit",
            "schema.veral",
            elsewhere.to_str().expect("text"),
            "--out",
            "second.json",
        ],
    );
    assert_eq!((code, out.is_empty()), (2, true), "{err}");
    assert!(err.contains("outside the working folder"), "{err}");
    assert!(!inside.join("second.json").exists());
    assert_eq!(
        std::env::current_dir().expect("the process folder"),
        before,
        "the process keeps its working folder"
    );
    let _ = std::fs::remove_dir_all(&inside);
    let _ = std::fs::remove_dir_all(&other);
}
