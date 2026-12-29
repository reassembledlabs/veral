//! The program `veral`: every input it reads is shape-checked, and a refusal is exit 2 with the reason on standard error
//! and nothing on standard output (R-132, R-136, R-137, R-145, R-148; scenarios S-44, S-46, S-49, S-50).
#[path = "../veral-verify/tests/common/mod.rs"]
mod common;

use common::{Scratch, lock_row, spec_value};
use serde_json::json;
use std::process::{Command, Output};

fn run(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_veral"))
        .args(arguments)
        .output()
        .expect("the program runs")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).to_string()
}

/// Reads one kind of file and returns the exit code with the standard error text.
fn read(kind: &str, scratch: &Scratch, name: &str, content: &str) -> (i32, String, String) {
    let path = scratch.write(name, content);
    let output = run(&["read", kind, path.to_str().expect("text path")]);
    (
        output.status.code().expect("an exit code"),
        text(&output.stdout),
        text(&output.stderr),
    )
}

fn assert_refused(result: &(i32, String, String), word: &str) {
    assert_eq!(result.0, 2, "exit 2: {result:?}");
    assert!(result.1.is_empty(), "nothing on standard output: {result:?}");
    assert!(result.2.contains(word), "the reason names `{word}`: {result:?}");
}

#[test]
fn r148_every_input_that_is_well_formed_is_read_with_exit_0() {
    let scratch = Scratch::new();
    let results = [
        read("spec", &scratch, "spec.json", &spec_value().to_string()),
        read(
            "lock",
            &scratch,
            "veral.lock",
            &format!("{}\n", lock_row("S-1").to_value()),
        ),
        read(
            "run-record",
            &scratch,
            "run.json",
            r#"{"run_id":"run-a","tree_fingerprint":"h2:x","exit_code":0,"tests":[{"test_id":"then_1","outcome":"pass"}]}"#,
        ),
        read(
            "events",
            &scratch,
            "veral.events",
            r#"{"claim":{"error_side":"none","evidence_kind":"proof","property":"property-a","verdict":"pass"},"inputs":{},"key":"h2:k","kind":"check","subject":"S-1","record_digests":["h2:green"],"run_ids":["run-a"]}"#,
        ),
        read(
            "approval",
            &scratch,
            "approval.json",
            r#"{"of":"R-1","pin":"aaaaaaaaaaaa","by":"person-a","at":"Placeholder"}"#,
        ),
        read(
            "implements",
            &scratch,
            "implements.json",
            r#"{"of":"R-1","root":"root-a","function":"function_a"}"#,
        ),
    ];
    let wanted = [
        "ok: spec: 2 items",
        "ok: lock: 1 rows",
        "ok: run-record: 1 tests",
        "ok: events: 1 lines",
        "ok: approval",
        "ok: implements",
    ];
    for (result, line) in results.iter().zip(wanted) {
        assert_eq!((result.0, result.1.trim(), result.2.as_str()), (0, line, ""));
    }
}

#[test]
fn r145_s49_a_spec_json_with_an_unknown_format_major_or_hash_scheme_is_exit_2() {
    let scratch = Scratch::new();
    let mut value = spec_value();
    value["format"] = json!("veral-spec/2");
    assert_refused(
        &read("spec", &scratch, "one.json", &value.to_string()),
        "format major",
    );
    let mut value = spec_value();
    value["hash_scheme"] = json!("h9");
    assert_refused(
        &read("spec", &scratch, "two.json", &value.to_string()),
        "hash_scheme",
    );
    let mut value = spec_value();
    value["produced_by"] = json!("unknown");
    value["digest"] = json!("changed");
    value["format_minor"] = json!(7);
    assert_eq!(read("spec", &scratch, "three.json", &value.to_string()).0, 0);
}

#[test]
fn r148_s50_a_spec_json_without_scenario_and_a_lock_row_without_a_field_are_exit_2() {
    let scratch = Scratch::new();
    let mut value = spec_value();
    value["items"]
        .as_array_mut()
        .expect("items")
        .retain(|item| item["class"] != "Scenario");
    assert_refused(
        &read("spec", &scratch, "spec.json", &value.to_string()),
        "Scenario",
    );
    let mut row = lock_row("S-1").to_value();
    row.as_object_mut().expect("row").remove("harness_hash");
    assert_refused(
        &read("lock", &scratch, "veral.lock", &row.to_string()),
        "harness_hash",
    );
}

#[test]
fn r132_s44_a_run_record_an_event_file_and_an_approval_record_that_lack_a_field_are_exit_2() {
    let scratch = Scratch::new();
    assert_refused(
        &read(
            "approval",
            &scratch,
            "approval.json",
            r#"{"of":"R-1","pin":"aaaaaaaaaaaa","at":"Placeholder"}"#,
        ),
        "by",
    );
    assert_refused(
        &read(
            "run-record",
            &scratch,
            "run.json",
            r#"{"run_id":"run-a","exit_code":0,"tests":[]}"#,
        ),
        "tree_fingerprint",
    );
    assert_refused(
        &read(
            "events",
            &scratch,
            "veral.events",
            r#"{"kind":"check","key":"h2:k"}"#,
        ),
        "claim",
    );
    assert_refused(
        &read(
            "implements",
            &scratch,
            "implements.json",
            r#"{"of":"R-1","root":"root-a"}"#,
        ),
        "function",
    );
}

#[test]
fn r209_an_event_line_with_no_run_ids_or_not_one_for_each_record_is_refused() {
    let scratch = Scratch::new();
    let line = |rest: &str| {
        format!(
            r#"{{"claim":{{"error_side":"none","evidence_kind":"proof","property":"property-a","verdict":"pass"}},"inputs":{{}},"key":"h2:k","kind":"check","subject":"S-1"{rest}}}"#
        )
    };
    for rest in [
        r#","record_digests":["h2:green"]"#,
        r#","record_digests":["h2:green"],"run_ids":[]"#,
        r#","record_digests":["h2:green"],"run_ids":[""]"#,
        r#","record_digests":["h2:green"],"run_ids":"run-a""#,
        r#","record_digests":["h2:red","h2:green"],"run_ids":["run-a"]"#,
        r#","run_ids":["run-a"]"#,
    ] {
        let result = read("events", &scratch, "veral.events", &line(rest));
        assert_refused(&result, "run_ids");
    }
}

#[test]
fn r148_a_file_that_is_missing_or_a_use_that_cannot_run_is_exit_2() {
    let scratch = Scratch::new();
    let missing = scratch.path().join("absent.json");
    let output = run(&["read", "spec", missing.to_str().expect("text path")]);
    assert_eq!((output.status.code(), output.stdout.is_empty()), (Some(2), true));
    assert!(text(&output.stderr).contains("cannot read"));
    let result = read("unknown-kind", &scratch, "any.json", "{}");
    assert_refused(&result, "unknown kind");
    for arguments in [
        &[][..],
        &["read"][..],
        &["read", "spec"][..],
        &["fingerprint"][..],
        &["other"][..],
    ] {
        let output = run(arguments);
        assert_eq!(output.status.code(), Some(2), "{arguments:?}");
        assert!(text(&output.stderr).contains("usage:"));
    }
}

#[test]
fn help_and_version_exit_0_on_stdout_and_no_args_exits_2() {
    for flag in ["-h", "--help", "help"] {
        let output = run(&[flag]);
        assert_eq!(output.status.code(), Some(0), "{flag}");
        assert_eq!(text(&output.stderr), "", "{flag}");
        let out = text(&output.stdout);
        assert!(out.contains("usage: veral <command>"), "{flag}: {out}");
        assert!(out.contains("veral check"), "{flag}: {out}");
        assert!(out.contains("veral verify"), "{flag}: {out}");
        assert!(out.contains("absolute record folders"), "{flag}: {out}");
        assert!(
            out.contains("TDD requires --red, --red-commit and --repo"),
            "{flag}: {out}"
        );
    }
    for flag in ["-V", "--version"] {
        let output = run(&[flag]);
        assert_eq!(output.status.code(), Some(0), "{flag}");
        assert_eq!(text(&output.stderr), "", "{flag}");
        assert!(
            text(&output.stdout).starts_with("veral "),
            "{flag}: {}",
            text(&output.stdout)
        );
    }
    let no_args = run(&[]);
    assert_eq!(no_args.status.code(), Some(2));
    assert_eq!(text(&no_args.stdout), "");
    assert!(text(&no_args.stderr).contains("usage: veral <command>"));

    let bad_core = run(&["check"]);
    assert_eq!(bad_core.status.code(), Some(2));
    assert!(text(&bad_core.stderr).contains("veral --help"));

    let bad_verify = run(&["read"]);
    assert_eq!(bad_verify.status.code(), Some(2));
    assert!(text(&bad_verify.stderr).contains("veral --help"));
}

fn config_with(results: &str, ignore: &str) -> String {
    format!(
        "Spec spec-a\n    schema     s.veral\n    files      a.veral\n    stubs      ids\n\nRoot root-a\n    spec       spec-a\n    language   rust\n    origin     new\n    scenarios  tests/scenarios\n    tree       .\n{ignore}    results    {results}\n"
    )
}

#[test]
fn r136_s46_a_config_with_results_inside_the_tree_and_not_ignored_is_exit_2() {
    let scratch = Scratch::new();
    let path = scratch.write("veral.config.veral", &config_with("target/out.xml", ""));
    let output = run(&[
        "fingerprint",
        path.to_str().expect("text path"),
        "root-a",
        scratch.path().join("records").to_str().expect("text"),
    ]);
    assert_eq!((output.status.code(), output.stdout.is_empty()), (Some(2), true));
    assert!(
        text(&output.stderr).contains("target/out.xml"),
        "{}",
        text(&output.stderr)
    );
}

#[test]
fn r136_s46_every_command_that_reads_a_config_refuses_results_inside_the_tree_and_an_ignore_that_covers_it() {
    let scratch = Scratch::new();
    let inside = scratch.write("inside.config.veral", &config_with("target/out.xml", ""));
    let output = run(&["read", "config", inside.to_str().expect("text path")]);
    assert_eq!((output.status.code(), output.stdout.is_empty()), (Some(2), true));
    assert!(
        text(&output.stderr).contains("target/out.xml"),
        "{}",
        text(&output.stderr)
    );
    let wide = scratch.write("wide.config.veral", &config_with("out.xml", "    ignore     .\n"));
    let output = run(&["read", "config", wide.to_str().expect("text path")]);
    assert_eq!((output.status.code(), output.stdout.is_empty()), (Some(2), true));
    assert!(
        text(&output.stderr).contains("covers"),
        "{}",
        text(&output.stderr)
    );
}

#[test]
fn r135_a_record_folder_that_is_not_absolute_is_exit_2() {
    let scratch = Scratch::new();
    let path = scratch.write(
        "veral.config.veral",
        &config_with("out.xml", "    ignore     out.xml\n"),
    );
    let output = run(&[
        "fingerprint",
        path.to_str().expect("text path"),
        "root-a",
        "records",
    ]);
    assert_eq!((output.status.code(), output.stdout.is_empty()), (Some(2), true));
    assert!(
        text(&output.stderr).contains("absolute"),
        "{}",
        text(&output.stderr)
    );
}

#[cfg(unix)]
#[test]
fn r135_a_link_that_leaves_the_config_folder_is_exit_2() {
    let scratch = Scratch::new();
    let elsewhere = Scratch::new();
    elsewhere.write("f.txt", "Placeholder outside");
    let path = scratch.write(
        "veral.config.veral",
        &config_with("out.xml", "    ignore     out.xml\n"),
    );
    scratch.write("src/a.txt", "Placeholder line A");
    std::os::unix::fs::symlink(elsewhere.path().join("f.txt"), scratch.path().join("src/l"))
        .expect("a link in a test folder");
    let output = run(&[
        "fingerprint",
        path.to_str().expect("text path"),
        "root-a",
        scratch.path().join("records").to_str().expect("text"),
    ]);
    assert_eq!((output.status.code(), output.stdout.is_empty()), (Some(2), true));
    assert!(
        text(&output.stderr).contains("leaves the folder"),
        "{}",
        text(&output.stderr)
    );
}

#[test]
fn r137_s46_the_ignore_list_is_printed_as_text_and_no_file_holds_it() {
    let scratch = Scratch::new();
    let path = scratch.write(
        "veral.config.veral",
        &config_with("target/out.xml", "    ignore     target\n"),
    );
    scratch.write("src/a.txt", "Placeholder line A");
    let before = scratch.files();
    let records = scratch.path().join("records");
    let arguments = [
        "fingerprint",
        path.to_str().expect("text path"),
        "root-a",
        records.to_str().expect("text"),
    ];
    let output = run(&arguments);
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    let printed = text(&output.stdout);
    let lines: Vec<&str> = printed.lines().collect();
    assert_eq!(lines.len(), 2, "{printed}");
    assert!(
        lines[0].starts_with("fingerprint root-a: h2:")
            && lines[0].len() == "fingerprint root-a: ".len() + 3 + 64
    );
    assert_eq!(lines[1], "ignore root-a: target, target/out.xml, records");
    assert_eq!(
        scratch.files(),
        before,
        "the ignore list is printed and written to no file"
    );
    let again = run(&arguments);
    assert_eq!(text(&again.stdout), printed, "the same tree gives the same line");
}

#[test]
fn r138_a_config_with_a_fault_is_exit_2_and_a_root_that_is_not_there_is_exit_2() {
    let scratch = Scratch::new();
    let bad = scratch.write("bad.veral", "Root root-a\n");
    let output = run(&["read", "config", bad.to_str().expect("text path")]);
    assert_eq!(output.status.code(), Some(2));
    let good = scratch.write("good.veral", &config_with("out.xml", "    ignore     out.xml\n"));
    let output = run(&["read", "config", good.to_str().expect("text path")]);
    assert_eq!(
        (output.status.code(), text(&output.stdout).trim().to_string()),
        (Some(0), "ok: config: 1 roots, 1 specs".to_string())
    );
    let output = run(&[
        "fingerprint",
        good.to_str().expect("text path"),
        "none",
        "records",
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert!(text(&output.stderr).contains("no Root `none`"));
}
