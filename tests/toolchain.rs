//! The toolchain commands: `veral emit` (the compiled form `veral-spec/1`), `veral check --format json` and `veral lint`.
//! Each test runs the built program. The golden files under `tests/fixtures/emit/` are compared byte for byte; a golden file that
//! does not exist yet is written by its test, which then fails once so that the new file is read before it is trusted.
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/veral-core");
const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/veral-core/tests/fixtures");

/// What one run of the program gave.
struct Run {
    code: i32,
    out: String,
    err: String,
}

fn veral_in(dir: &Path, args: &[&str]) -> Run {
    let output = Command::new(env!("CARGO_BIN_EXE_veral"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("the veral program starts");
    Run {
        code: output.status.code().expect("the program ends with an exit code"),
        out: String::from_utf8(output.stdout).expect("stdout is text"),
        err: String::from_utf8(output.stderr).expect("stderr is text"),
    }
}

/// A fresh empty folder under the target folder, named for the test.
fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("toolchain")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a scratch folder");
    dir
}

fn text(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()))
}

fn s(path: &Path) -> &str {
    path.to_str().expect("a path that is text")
}

/// `veral emit <schema> <data>... --out <out> [--spec <spec>]` in `dir`.
fn emit_to(dir: &Path, schema: &str, data: &[&str], out: &Path, spec: Option<&str>) -> Run {
    let mut args = vec!["emit", schema];
    args.extend_from_slice(data);
    args.extend_from_slice(&["--out", s(out)]);
    if let Some(spec) = spec {
        args.extend_from_slice(&["--spec", spec]);
    }
    veral_in(dir, &args)
}

/// The emitted text of a run that must succeed.
fn emitted(dir: &Path, schema: &str, data: &[&str], spec: Option<&str>, name: &str) -> String {
    let out = scratch(name).join("spec.json");
    let run = emit_to(dir, schema, data, &out, spec);
    assert_eq!(run.code, 0, "stderr: {}", run.err);
    assert_eq!(run.err, "");
    text(&out)
}

fn json(text: &str) -> Value {
    serde_json::from_str(text).expect("the output is JSON")
}

// ---- golden bytes ----

/// An older emit: the only kind of file that `--out` may replace or remove (SPEC O20).
const OLD_EMIT: &str = "{\"format\": \"veral-spec/1\"}\n";

/// Compares `actual` with the golden file; a missing golden file is written and the test fails once.
/// This is how the goldens were first made, so they come from the code under test. That is accepted because the test fails
/// that once and the file is read before it is trusted, and because `h2_hashes_of_a_tiny_set_have_exact_values` pins hashes
/// that were computed outside the program.
fn golden(name: &str, actual: &str) {
    let path = Path::new(FIXTURES).join("emit").join(name);
    if !path.exists() {
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("the golden folder");
        std::fs::write(&path, actual).expect("the golden file is written");
        panic!(
            "the golden file {name} did not exist; it was written from this run. Read it, then run the tests again."
        );
    }
    assert_eq!(actual, text(&path), "the golden file {name} differs");
    assert!(!actual.contains(ROOT), "an absolute path is in the output");
    assert!(!actual.contains("/Users"), "a user path is in the output");
}

const PASSWORD_RESET: [&str; 4] = [
    "examples/schema.veral",
    "examples/people.veral",
    "examples/outcomes.veral",
    "examples/password-reset.veral",
];

#[test]
fn golden_bytes_of_the_password_reset_example_and_two_runs_agree() {
    let first = emitted(
        Path::new(ROOT),
        PASSWORD_RESET[0],
        &PASSWORD_RESET[1..],
        Some("password-reset"),
        "golden-a",
    );
    let second = emitted(
        Path::new(ROOT),
        PASSWORD_RESET[0],
        &PASSWORD_RESET[1..],
        Some("password-reset"),
        "golden-b",
    );
    assert_eq!(first, second, "two runs on the same input differ");
    assert!(first.ends_with("}\n"), "the output ends with one newline");
    assert!(
        first.starts_with("{\n  \"checked\": ["),
        "two-space indent and sorted keys"
    );
    golden("password-reset.spec.json", &first);
}

#[test]
fn golden_bytes_of_the_bookmarks_example() {
    let data = [
        "examples/bookmarks/people.veral",
        "examples/bookmarks/outcomes.veral",
        "examples/bookmarks/requirements.veral",
    ];
    let actual = emitted(
        Path::new(ROOT),
        "examples/schema.veral",
        &data,
        Some("bookmarks"),
        "golden-bookmarks",
    );
    golden("bookmarks.spec.json", &actual);
}

#[test]
fn golden_bytes_of_the_cli_tool_example() {
    let data = [
        "examples/cli-tool/people.veral",
        "examples/cli-tool/outcomes.veral",
        "examples/cli-tool/requirements.veral",
    ];
    let actual = emitted(
        Path::new(ROOT),
        "examples/schema.veral",
        &data,
        Some("cli-tool"),
        "golden-cli-tool",
    );
    golden("cli-tool.spec.json", &actual);
}

// ---- the hashes, pinned with exact values ----

/// The expected values were computed outside the program, with `shasum -a 256` on the bytes SPEC 12.2 lists
/// (`class NUL id NUL`, then `name TAB value NEWLINE` for each unmarked field in schema order, reference values sorted, text
/// values in the order written; a rank item with its ids sorted in each tier). The set has one `unhashed` field (`title`), one
/// repeated reference field (`parts`, written `p-2` then `p-10`, hashed `p-10` then `p-2`: byte order) and one repeated text
/// field (`lines`, kept as written).
#[test]
fn h2_hashes_of_a_tiny_set_have_exact_values() {
    let root = Path::new(ROOT).join("tests/fixtures/emit/tiny");
    let actual = json(&emitted(
        &root,
        "schema.veral",
        &["data.veral"],
        Some("tiny"),
        "tiny",
    ));
    assert_eq!(
        actual["schema_hash"],
        "h2:f2f5b18bc2d8497cf8ccafb988bd42c190c95e356fe0ecdf38bfe82eb892a206"
    );
    let want = [
        (
            "Part",
            "p-2",
            "3f41268d73e3c358505746317258bdd03daf008e22ac187da5a01a507edf51c4",
        ),
        (
            "Part",
            "p-10",
            "8474b64657ac9790c1531ff7e8cac6eb41699b58f08104b81b444f3007fae246",
        ),
        (
            "Box",
            "B-1",
            "09cf5aa35cb442ef3330c1bf5d6d7e5459dcfcd40d5848f393eba5de36715930",
        ),
        (
            "Box",
            "B-2",
            "95a5d0fa462534ff852ebd2fbcfb74346c89f52f9e83a07c8b9dceec02c14145",
        ),
        (
            "rank",
            "Box",
            "ec78750bf9756b08d72ecafd00aa6439a8cc07c733eddc22f793b66ec0ce76f5",
        ),
    ];
    let want: Vec<(String, String, String)> = want
        .iter()
        .map(|(class, id, hash)| (class.to_string(), id.to_string(), format!("h2:{hash}")))
        .collect();
    assert_eq!(hashes(&actual), want);
    assert_eq!(
        actual["digest"],
        "h2:b61bc5c69d40d97b4fdb7739f357fb8ededc7f8770100387c45b2be75211fdf8"
    );
    assert_eq!(
        item(&actual, "Box", "B-1")["fields"]
            .as_array()
            .expect("fields")
            .len(),
        7,
        "the unhashed title stays in fields"
    );
    assert_eq!(actual["hash_scheme"], "h2");
    assert_eq!(actual["format"], "veral-spec/1");
    assert_eq!(actual["produced_by"]["tool"], "veral");
    assert_eq!(actual["produced_by"]["version"], env!("CARGO_PKG_VERSION"));
}

#[test]
fn without_spec_the_spec_is_null_the_qualified_ids_use_an_underscore_and_nothing_is_a_sentence() {
    let root = Path::new(ROOT).join("docs/first");
    let text = emitted(&root, "schema.veral", &["first.veral"], None, "no-spec");
    let actual = json(&text);
    assert_eq!(actual["spec"], Value::Null);
    let box_item = item(&actual, "Box", "B-1");
    assert_eq!(box_item["qid"], "_:Box:B-1");
    assert_eq!(box_item["derived"], serde_json::json!({}));
    assert!(
        !text.contains("\"sentence\""),
        "a schema without the show fields has no sentence"
    );
}

// ---- reading the output ----

fn hashes(value: &Value) -> Vec<(String, String, String)> {
    value["items"]
        .as_array()
        .expect("items")
        .iter()
        .map(|each| {
            let get = |key: &str| each[key].as_str().expect("a string").to_string();
            (get("class"), get("id"), get("hash"))
        })
        .collect()
}

fn item<'a>(value: &'a Value, class: &str, id: &str) -> &'a Value {
    value["items"]
        .as_array()
        .expect("items")
        .iter()
        .find(|each| each["class"] == class && each["id"] == id)
        .unwrap_or_else(|| panic!("no item {class} {id}"))
}

// ---- invariance: edits that change no meaning ----

const WORKSPACE_FILES: [&str; 4] = [
    "schema.veral",
    "people.veral",
    "outcomes.veral",
    "password-reset.veral",
];
const DATA: [&str; 3] = ["people.veral", "outcomes.veral", "password-reset.veral"];

/// A scratch folder holding copies of the password-reset example.
fn workspace(name: &str) -> PathBuf {
    let dir = scratch(name);
    for file in WORKSPACE_FILES {
        std::fs::copy(Path::new(ROOT).join("examples").join(file), dir.join(file)).expect("a copy");
    }
    dir
}

fn emit_workspace(dir: &Path, data: &[&str]) -> Value {
    let out = dir.join("spec.json");
    let run = emit_to(dir, "schema.veral", data, &out, Some("password-reset"));
    assert_eq!(run.code, 0, "stderr: {}", run.err);
    json(&text(&out))
}

/// Edits one file of a workspace; the edit must change it.
fn edit(dir: &Path, file: &str, mut change: impl FnMut(&str) -> String) {
    let before = text(&dir.join(file));
    let after = change(&before);
    assert_ne!(before, after, "the edit of {file} changed nothing");
    std::fs::write(dir.join(file), after).expect("the edit is written");
}

fn replace_once(from: &'static str, to: &'static str) -> impl Fn(&str) -> String {
    move |before| {
        assert_eq!(
            before.matches(from).count(),
            1,
            "`{from}` is not in the file exactly once"
        );
        before.replace(from, to)
    }
}

/// The blocks of a data file: what comes before the first header, and each block with the comments and blank lines after it.
fn split_blocks(source: &str) -> (String, Vec<String>) {
    let mut before = String::new();
    let mut blocks: Vec<String> = Vec::new();
    for line in source.lines() {
        if line.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
            blocks.push(String::new());
        }
        let target = blocks.last_mut().unwrap_or(&mut before);
        target.push_str(line);
        target.push('\n');
    }
    (before, blocks)
}

fn assert_same_meaning(original: &Value, changed: &Value) {
    assert_eq!(hashes(original), hashes(changed), "an item hash moved");
    assert_eq!(original["digest"], changed["digest"], "the digest moved");
    assert_eq!(original["schema_hash"], changed["schema_hash"]);
    assert_eq!(original["links"], changed["links"]);
}

#[test]
fn reordering_blocks_moves_only_the_map() {
    let dir = workspace("reorder-blocks");
    let original = emit_workspace(&dir, &DATA);
    edit(&dir, "password-reset.veral", |before| {
        let (head, blocks) = split_blocks(before);
        let reversed: Vec<String> = blocks.into_iter().rev().collect();
        format!("{head}{}", reversed.concat())
    });
    let changed = emit_workspace(&dir, &DATA);
    assert_same_meaning(&original, &changed);
    assert_eq!(original["items"], changed["items"], "fields and derived differ");
    assert_ne!(original["map"], changed["map"], "the map should have moved");
}

#[test]
fn adding_comments_and_blank_lines_moves_only_the_map() {
    let dir = workspace("comments");
    let original = emit_workspace(&dir, &DATA);
    edit(&dir, "password-reset.veral", |before| {
        before
            .replace(
                "\nRequirement R-1\n",
                "\n# Placeholder comment A\n\n\nRequirement R-1\n    # Placeholder comment B\n",
            )
            .replace("\nTerm account\n", "\n\n\nTerm account\n")
    });
    let changed = emit_workspace(&dir, &DATA);
    assert_same_meaning(&original, &changed);
    assert_eq!(original["items"], changed["items"]);
    assert_ne!(original["map"], changed["map"]);
}

#[test]
fn re_wrapping_a_continued_value_moves_only_the_map() {
    let dir = workspace("rewrap");
    let original = emit_workspace(&dir, &DATA);
    edit(
        &dir,
        "password-reset.veral",
        replace_once(
            "    when       a user opens a reset link that is more than one hour old\n",
            "    when       a user opens a reset link that\n        is more than one hour old\n",
        ),
    );
    let changed = emit_workspace(&dir, &DATA);
    assert_same_meaning(&original, &changed);
    assert_eq!(
        original["items"], changed["items"],
        "the joined value should be the same"
    );
    assert_ne!(original["map"], changed["map"]);
}

#[test]
fn moving_a_block_to_a_second_file_moves_only_the_map() {
    let dir = workspace("second-file");
    let original = emit_workspace(&dir, &DATA);
    let mut moved = String::new();
    edit(&dir, "password-reset.veral", |before| {
        let (head, blocks) = split_blocks(before);
        let (taken, kept): (Vec<String>, Vec<String>) = blocks
            .into_iter()
            .partition(|block| block.starts_with("Term link\n"));
        moved = taken.concat();
        format!("{head}{}", kept.concat())
    });
    assert!(moved.starts_with("Term link\n"), "the block was not found");
    std::fs::write(dir.join("extra.veral"), &moved).expect("the second file");
    let changed = emit_workspace(
        &dir,
        &[
            "people.veral",
            "outcomes.veral",
            "password-reset.veral",
            "extra.veral",
        ],
    );
    assert_same_meaning(&original, &changed);
    assert_eq!(original["items"], changed["items"]);
    let sources = changed["map"]["sources"].as_array().expect("sources");
    assert_eq!(sources.len(), 4);
    assert_eq!(sources[3]["file"], "extra.veral");
    assert_ne!(original["map"], changed["map"]);
}

#[test]
fn reordering_field_lines_inside_a_block_moves_the_fields_order_and_no_hash() {
    let dir = workspace("field-order");
    let original = emit_workspace(&dir, &DATA);
    edit(
        &dir,
        "password-reset.veral",
        replace_once(
            "    when       a user submits the reset form with a registered email address\n    response   send a reset link to that address.\n",
            "    response   send a reset link to that address.\n    when       a user submits the reset form with a registered email address\n",
        ),
    );
    let changed = emit_workspace(&dir, &DATA);
    assert_same_meaning(&original, &changed);
    assert_ne!(
        item(&original, "Requirement", "R-2")["fields"],
        item(&changed, "Requirement", "R-2")["fields"],
        "the fields keep the written order, so this order moves"
    );
    assert_eq!(
        item(&original, "Requirement", "R-2")["derived"],
        item(&changed, "Requirement", "R-2")["derived"]
    );
    assert_eq!(
        item(&original, "Requirement", "R-3"),
        item(&changed, "Requirement", "R-3")
    );
    assert_ne!(original["map"], changed["map"]);
}

// ---- one edit, rank ----

#[test]
fn changing_one_field_value_moves_exactly_that_items_hash_and_the_digest() {
    let dir = workspace("one-edit");
    let original = emit_workspace(&dir, &DATA);
    edit(
        &dir,
        "password-reset.veral",
        replace_once(
            "    response   reject the link and show an expired-link message.\n",
            "    response   reject the link and show an expired-link notice.\n",
        ),
    );
    let changed = emit_workspace(&dir, &DATA);
    let moved: Vec<(String, String)> = hashes(&original)
        .into_iter()
        .zip(hashes(&changed))
        .filter(|(before, after)| before.2 != after.2)
        .map(|(before, _)| (before.0, before.1))
        .collect();
    assert_eq!(moved, vec![("Requirement".to_string(), "R-3".to_string())]);
    assert_ne!(original["digest"], changed["digest"]);
    assert_eq!(original["schema_hash"], changed["schema_hash"]);
}

#[test]
fn the_rank_block_is_the_last_item_and_moving_an_outcome_to_another_tier_moves_its_hash_and_the_digest() {
    let dir = workspace("rank-move");
    let original = emit_workspace(&dir, &DATA);
    let last = original["items"]
        .as_array()
        .expect("items")
        .last()
        .expect("an item")
        .clone();
    assert_eq!(last["class"], "rank");
    assert_eq!(last["id"], "Outcome");
    assert_eq!(last["fields"], serde_json::json!([["1", "O-1"], ["2", "O-2"]]));
    assert_eq!(
        item(&original, "Requirement", "R-6")["derived"]["priority"],
        serde_json::json!({"state": "provisional", "tier": 2})
    );
    assert_eq!(
        item(&original, "Requirement", "R-1")["derived"]["priority"],
        serde_json::json!({"state": "ranked", "tier": 1})
    );

    edit(&dir, "outcomes.veral", replace_once("    2  O-2", "    3  O-2"));
    let changed = emit_workspace(&dir, &DATA);
    let moved: Vec<(String, String)> = hashes(&original)
        .into_iter()
        .zip(hashes(&changed))
        .filter(|(before, after)| before.2 != after.2)
        .map(|(before, _)| (before.0, before.1))
        .collect();
    assert_eq!(moved, vec![("rank".to_string(), "Outcome".to_string())]);
    assert_ne!(original["digest"], changed["digest"]);
    assert_eq!(
        item(&changed, "Requirement", "R-6")["derived"]["priority"],
        serde_json::json!({"state": "provisional", "tier": 3})
    );
}

#[test]
fn a_requirement_that_serves_an_unranked_outcome_is_unranked_with_a_null_tier() {
    let dir = workspace("unranked");
    edit(&dir, "outcomes.veral", replace_once("    2  O-2", ""));
    let changed = emit_workspace(&dir, &DATA);
    assert_eq!(
        item(&changed, "Requirement", "R-6")["derived"]["priority"],
        serde_json::json!({"state": "unranked", "tier": null})
    );
}

#[test]
fn derived_holds_the_sentence_the_word_count_and_the_sorted_scenarios_and_links_follow_the_fields() {
    let dir = workspace("derived");
    let actual = emit_workspace(&dir, &DATA);
    let r5 = item(&actual, "Requirement", "R-5");
    let sentence = "If a reset link is used a second time, then the reset service shall refuse the second use and leave the account unchanged.";
    assert_eq!(r5["derived"]["sentence"], sentence);
    assert_eq!(r5["derived"]["words"], sentence.split_whitespace().count());
    assert_eq!(r5["derived"]["verified_by"], serde_json::json!(["S-2"]));
    assert_eq!(r5["qid"], "password-reset:Requirement:R-5");
    let links = actual["links"].as_array().expect("links");
    let wanted =
        serde_json::json!({"type": "serves", "from": ["Requirement", "R-5"], "to": ["Outcome", "O-1"]});
    assert!(links.contains(&wanted), "the serves link is missing");
    // the two lists are the strings that the pass message prints
    let check = veral_in(
        &dir,
        &[
            "check",
            "schema.veral",
            "people.veral",
            "outcomes.veral",
            "password-reset.veral",
        ],
    );
    let line = |label: &str| {
        check
            .out
            .lines()
            .find_map(|line| line.strip_prefix(label))
            .unwrap_or_else(|| panic!("no {label} line"))
            .trim()
            .to_string()
    };
    let joined = |key: &str| {
        actual[key]
            .as_array()
            .expect("a list")
            .iter()
            .map(|each| each.as_str().expect("a string"))
            .collect::<Vec<_>>()
            .join("; ")
    };
    assert_eq!(joined("checked"), line("checked:"));
    assert_eq!(joined("not_checked"), line("not checked:"));
}

#[test]
fn items_are_in_class_order_and_then_in_numeric_aware_id_order() {
    let dir = scratch("numeric-order");
    let data = "Term thing\n    word       thing\n\nRequirement R-10\n    system     thing\n    obligation shall\n    response   placeholder.\n    status     draft\n\nRequirement R-2\n    system     thing\n    obligation shall\n    response   placeholder.\n    status     draft\n\nRequirement R-1\n    system     thing\n    obligation shall\n    response   placeholder.\n    status     draft\n";
    std::fs::write(dir.join("data.veral"), data).expect("a data file");
    let schema = format!("{FIXTURES}/lint/schema.veral");
    let actual = json(&emitted(
        &dir,
        &schema,
        &["data.veral"],
        Some("order"),
        "numeric-order-out",
    ));
    let ids: Vec<String> = hashes(&actual).into_iter().map(|(_, id, _)| id).collect();
    assert_eq!(ids, ["thing", "R-1", "R-2", "R-10"]);
}

// ---- refusals ----

#[test]
fn a_fault_exits_1_writes_no_file_and_removes_an_older_one() {
    let dir = workspace("fault");
    edit(
        &dir,
        "password-reset.veral",
        replace_once("Requirement R-1\n", "Requirement R-1\n    bogus      x\n"),
    );
    let out = dir.join("spec.json");
    std::fs::write(&out, OLD_EMIT).expect("an older file");
    let run = emit_to(&dir, "schema.veral", &DATA, &out, Some("password-reset"));
    assert_eq!(run.code, 1, "stderr: {}", run.err);
    assert_eq!(run.out, "");
    assert!(run.err.contains("error: unknown-field"), "stderr: {}", run.err);
    assert!(!out.exists(), "the older file is still there");
    let again = emit_to(&dir, "schema.veral", &DATA, &out, Some("password-reset"));
    assert_eq!(again.code, 1);
    assert!(!out.exists(), "a failed emit wrote a file");
}

#[test]
fn an_input_outside_the_working_folder_is_refused_and_removes_an_older_file() {
    let root = scratch("outside");
    let (outer, inner) = (root.join("outer"), root.join("inner"));
    std::fs::create_dir_all(&outer).expect("outer");
    std::fs::create_dir_all(&inner).expect("inner");
    for file in WORKSPACE_FILES {
        std::fs::copy(Path::new(ROOT).join("examples").join(file), outer.join(file)).expect("a copy");
    }
    let out = inner.join("spec.json");
    std::fs::write(&out, OLD_EMIT).expect("an older file");
    let data = [
        "../outer/people.veral",
        "../outer/outcomes.veral",
        "../outer/password-reset.veral",
    ];
    let run = emit_to(
        &inner,
        "../outer/schema.veral",
        &data,
        &out,
        Some("password-reset"),
    );
    assert_eq!(run.code, 2, "stderr: {}", run.err);
    assert!(
        run.err.contains("outside the working folder"),
        "stderr: {}",
        run.err
    );
    assert!(!out.exists(), "the older file is still there");
    // the schema is not recorded in the output, so it may be anywhere
    for file in &DATA {
        std::fs::copy(outer.join(file), inner.join(file)).expect("a copy");
    }
    let fine = emit_to(
        &inner,
        "../outer/schema.veral",
        &DATA,
        &out,
        Some("password-reset"),
    );
    assert_eq!(fine.code, 0, "stderr: {}", fine.err);
}

#[test]
fn a_schema_with_requirements_needs_a_spec_and_the_spec_is_one_word() {
    let dir = workspace("spec-needed");
    let out = dir.join("spec.json");
    std::fs::write(&out, OLD_EMIT).expect("an older file");
    let missing = emit_to(&dir, "schema.veral", &DATA, &out, None);
    assert_eq!(missing.code, 2, "stderr: {}", missing.err);
    assert!(missing.err.contains("--spec"), "stderr: {}", missing.err);
    assert!(!out.exists(), "the older file is still there");
    for bad in ["two words", "a:b", ""] {
        std::fs::write(&out, OLD_EMIT).expect("an older file, made again for each case");
        let run = emit_to(&dir, "schema.veral", &DATA, &out, Some(bad));
        assert_eq!(run.code, 2, "spec `{bad}`; stderr: {}", run.err);
        assert!(run.err.contains("--spec"), "stderr: {}", run.err);
        assert!(!out.exists(), "spec `{bad}` left the older file");
    }
}

#[test]
fn every_argument_refusal_of_emit_removes_the_older_file() {
    let dir = workspace("argument-refusals");
    let out = dir.join("spec.json");
    let out_text = s(&out);
    let cases: [&[&str]; 4] = [
        &[
            "emit",
            "schema.veral",
            "people.veral",
            "--out",
            out_text,
            "--spec",
        ],
        &["emit", "schema.veral", "--out", out_text, "--spec", "x"],
        &[
            "emit",
            "schema.veral",
            "people.veral",
            "--out",
            out_text,
            "--spec",
            "x",
            "--spec",
            "y",
        ],
        &[
            "emit",
            "schema.veral",
            "people.veral",
            "--out",
            out_text,
            "--nope",
        ],
    ];
    for args in cases {
        std::fs::write(&out, OLD_EMIT).expect("an older file, made again for each case");
        let run = veral_in(&dir, args);
        assert_eq!(run.code, 2, "{args:?}; stderr: {}", run.err);
        assert!(!out.exists(), "{args:?} left the older file");
    }
}

// ---- --out replaces only an older emit (SPEC O20) ----

#[test]
fn a_file_that_is_not_a_spec_is_never_removed_not_on_a_fault_and_not_on_success() {
    let dir = workspace("not-a-spec");
    let notes = dir.join("notes.md");
    std::fs::write(&notes, "important\n").expect("a notes file");
    let ok = emit_to(&dir, "schema.veral", &DATA, &notes, Some("x"));
    assert_eq!(ok.code, 2, "stderr: {}", ok.err);
    assert!(ok.err.contains("not a veral-spec file"), "stderr: {}", ok.err);
    assert_eq!(text(&notes), "important\n");
    edit(
        &dir,
        "password-reset.veral",
        replace_once("Requirement R-1\n", "Requirement R-1\n    bogus      x\n"),
    );
    let fault = emit_to(&dir, "schema.veral", &DATA, &notes, Some("x"));
    assert_eq!(fault.code, 2, "stderr: {}", fault.err);
    assert_eq!(text(&notes), "important\n");
    // JSON that is not a veral-spec file is refused too
    std::fs::write(&notes, "{\"format\": \"other/1\"}\n").expect("json");
    assert_eq!(emit_to(&dir, "schema.veral", &DATA, &notes, Some("x")).code, 2);
    assert_eq!(text(&notes), "{\"format\": \"other/1\"}\n");
}

#[test]
fn an_older_emit_is_replaced_and_the_new_one_is_a_whole_file() {
    let dir = workspace("replace-old");
    let out = dir.join("spec.json");
    std::fs::write(&out, OLD_EMIT).expect("an older file");
    let run = emit_to(&dir, "schema.veral", &DATA, &out, Some("password-reset"));
    assert_eq!(run.code, 0, "stderr: {}", run.err);
    assert_eq!(json(&text(&out))["spec"], "password-reset");
    let left: Vec<String> = std::fs::read_dir(&dir)
        .expect("the folder")
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .filter(|name| name.contains("tmp"))
        .collect();
    assert!(left.is_empty(), "a temporary file is left: {left:?}");
}

#[test]
fn a_directory_and_a_symlink_to_a_non_spec_file_or_to_an_input_are_refused_untouched() {
    use std::os::unix::fs::symlink;
    let dir = workspace("out-kinds");
    let folder = dir.join("folder");
    std::fs::create_dir(&folder).expect("a folder");
    let directory = emit_to(&dir, "schema.veral", &DATA, &folder, Some("x"));
    assert_eq!(directory.code, 2, "stderr: {}", directory.err);
    assert!(folder.is_dir());
    std::fs::write(dir.join("notes.md"), "important\n").expect("notes");
    symlink(dir.join("notes.md"), dir.join("link-notes")).expect("a link");
    let to_notes = emit_to(&dir, "schema.veral", &DATA, &dir.join("link-notes"), Some("x"));
    assert_eq!(to_notes.code, 2, "stderr: {}", to_notes.err);
    assert_eq!(text(&dir.join("notes.md")), "important\n");
    assert!(dir.join("link-notes").is_symlink(), "the link was replaced");
    symlink(dir.join("people.veral"), dir.join("link-input")).expect("a link");
    let before = text(&dir.join("people.veral"));
    let to_input = emit_to(&dir, "schema.veral", &DATA, &dir.join("link-input"), Some("x"));
    assert_eq!(to_input.code, 2, "stderr: {}", to_input.err);
    assert_eq!(before, text(&dir.join("people.veral")), "the input was changed");
}

#[test]
fn spacing_inside_a_value_counts_in_the_item_hash() {
    let dir = workspace("inner-space");
    let original = emit_workspace(&dir, &DATA);
    edit(
        &dir,
        "password-reset.veral",
        replace_once(
            "send a reset link to that address.",
            "send a  reset link to that address.",
        ),
    );
    let changed = emit_workspace(&dir, &DATA);
    assert_ne!(
        item(&original, "Requirement", "R-2")["hash"],
        item(&changed, "Requirement", "R-2")["hash"]
    );
}

#[test]
fn out_is_required_and_may_not_name_an_input() {
    let dir = workspace("out-needed");
    let run = veral_in(&dir, &["emit", "schema.veral", "people.veral", "--spec", "x"]);
    assert_eq!(run.code, 2);
    assert!(run.err.contains("needs --out"), "stderr: {}", run.err);
    let before = text(&dir.join("people.veral"));
    let same = emit_to(
        &dir,
        "schema.veral",
        &["people.veral"],
        &dir.join("people.veral"),
        Some("x"),
    );
    assert_eq!(same.code, 2, "stderr: {}", same.err);
    assert!(same.err.contains("is an input"), "stderr: {}", same.err);
    assert_eq!(
        before,
        text(&dir.join("people.veral")),
        "an input was removed or changed"
    );
}

// ---- check --format json ----

fn check_json(args: &[&str]) -> Run {
    let mut all = vec!["check"];
    all.extend_from_slice(args);
    all.extend_from_slice(&["--format", "json"]);
    veral_in(Path::new(FIXTURES), &all)
}

#[test]
fn check_format_json_gives_one_object_on_a_pass_and_nothing_on_stderr() {
    let run = check_json(&["schema.veral", "good.veral"]);
    assert_eq!(run.code, 0);
    assert_eq!(run.err, "");
    assert!(run.out.ends_with("}\n"));
    assert_eq!(
        json(&run.out),
        serde_json::json!({"format": "veral-check/1", "ok": true, "faults": []})
    );
}

#[test]
fn check_format_json_gives_the_faults_with_code_file_line_column_and_message() {
    let run = check_json(&["schema.veral", "unknown_field.veral"]);
    assert_eq!(run.code, 1);
    assert_eq!(run.err, "");
    let actual = json(&run.out);
    assert_eq!(actual["format"], "veral-check/1");
    assert_eq!(actual["ok"], false);
    let fault = &actual["faults"][0];
    assert_eq!(fault["code"], "unknown-field");
    assert_eq!(fault["file"], "unknown_field.veral");
    let (line, column) = (
        fault["line"].as_u64().expect("a line"),
        fault["column"].as_u64().expect("a column"),
    );
    assert!(
        fault["message"]
            .as_str()
            .is_some_and(|message| !message.is_empty())
    );
    // the place is the one that the text output gives
    let text_run = veral_in(
        Path::new(FIXTURES),
        &["check", "schema.veral", "unknown_field.veral"],
    );
    assert!(
        text_run
            .err
            .contains(&format!("  unknown_field.veral:{line}:{column}\n")),
        "stderr: {}",
        text_run.err
    );
}

#[test]
fn check_format_json_codes_are_the_nine_kind_names() {
    let cases = [
        ("unknown-field", "unknown_field.veral"),
        ("unknown-term", "unknown_term.veral"),
        ("bad-id", "bad_id.veral"),
        ("rule-failed", "rule_failed.veral"),
        ("unknown-value", "unknown_value.veral"),
        ("missing-field", "missing_field.veral"),
        ("repeated-field", "repeated_field.veral"),
        ("unknown-class", "unknown_class.veral"),
        ("syntax", "syntax_tab.veral"),
    ];
    for (code, file) in cases {
        let run = check_json(&["schema.veral", file]);
        assert_eq!(run.code, 1, "{file}");
        let faults = json(&run.out)["faults"].clone();
        let found = faults
            .as_array()
            .expect("faults")
            .iter()
            .any(|fault| fault["code"] == code);
        assert!(found, "{file} gave no fault with the code {code}: {faults}");
    }
}

#[test]
fn check_format_text_is_the_default_and_a_bad_format_is_refused() {
    let plain = veral_in(Path::new(FIXTURES), &["check", "schema.veral", "good.veral"]);
    let named = veral_in(
        Path::new(FIXTURES),
        &["check", "schema.veral", "good.veral", "--format", "text"],
    );
    assert_eq!(
        (plain.code, &plain.out, &plain.err),
        (named.code, &named.out, &named.err)
    );
    let bad = veral_in(
        Path::new(FIXTURES),
        &["check", "schema.veral", "good.veral", "--format", "xml"],
    );
    assert_eq!(bad.code, 2);
    assert!(bad.err.contains("--format"), "stderr: {}", bad.err);
}

// ---- lint ----

fn lint(args: &[&str]) -> Run {
    let mut all = vec!["lint", "schema.veral", "terms.veral"];
    all.extend_from_slice(args);
    veral_in(&Path::new(FIXTURES).join("lint"), &all)
}

const BANNED: &str = "which is banned. Say it in exact words instead.";
const NO_SOURCE: &str = "there is no source line. Add one that says where the requirement comes from.";

#[test]
fn lint_a_clean_requirement_has_no_findings() {
    let run = lint(&["clean.veral"]);
    assert_eq!(
        (run.code, run.out.as_str(), run.err.as_str()),
        (0, "0 findings in 1 requirement.\n", "")
    );
}

#[test]
fn lint_a_sentence_of_25_words_is_clean_and_one_of_26_words_is_found() {
    let at_the_limit = lint(&["w25.veral"]);
    assert_eq!(
        (at_the_limit.code, at_the_limit.out.as_str()),
        (0, "0 findings in 1 requirement.\n")
    );
    let over = lint(&["w26.veral"]);
    assert_eq!(over.code, 1);
    assert_eq!(
        over.out,
        "w26.veral:1: R-12: the sentence has 26 words; the most is 25. Shorten it or split it into two requirements.\n1 finding in 1 requirement.\n"
    );
}

#[test]
fn lint_ignores_case_and_the_width_of_spaces_and_needs_a_word_boundary_before_a_phrase() {
    let caps = lint(&["caps.veral"]);
    assert_eq!(caps.code, 1);
    assert_eq!(
        caps.out,
        format!(
            "caps.veral:1: R-13: the sentence uses \"should\", {BANNED}\ncaps.veral:1: R-13: the sentence uses \"properly\", {BANNED}\ncaps.veral:1: R-13: the sentence uses \"as needed\", {BANNED}\n3 findings in 1 requirement.\n"
        )
    );
    let boundary = lint(&["boundary.veral"]);
    assert_eq!(
        (boundary.code, boundary.out.as_str()),
        (0, "0 findings in 1 requirement.\n"),
        "dismay, mayday, shoulder and unshould hold a banned word but are not the word"
    );
}

#[test]
fn lint_finds_a_sentence_of_more_than_25_words() {
    let run = lint(&["long.veral"]);
    assert_eq!(run.code, 1);
    assert_eq!(
        run.out,
        "long.veral:1: R-2: the sentence has 28 words; the most is 25. Shorten it or split it into two requirements.\n1 finding in 1 requirement.\n"
    );
}

#[test]
fn lint_finds_each_banned_word_as_a_whole_word_only() {
    let run = lint(&["banned.veral"]);
    assert_eq!(run.code, 1);
    let want = format!(
        "banned.veral:1: R-3: the sentence uses \"may\", {BANNED}\nbanned.veral:1: R-3: the sentence uses \"etc.\", {BANNED}\nbanned.veral:1: R-3: the sentence uses \"properly\", {BANNED}\nbanned.veral:1: R-3: the sentence uses \"as needed\", {BANNED}\n4 findings in 1 requirement.\n"
    );
    assert_eq!(run.out, want, "`mayor` and `shoulder` are not banned words");
}

#[test]
fn lint_finds_an_obligation_that_is_not_shall() {
    let run = lint(&["obligation.veral"]);
    assert_eq!(run.code, 1);
    assert_eq!(
        run.out,
        format!(
            "obligation.veral:1: R-4: the sentence uses \"should\", {BANNED}\nobligation.veral:1: R-4: the obligation is \"should\", not \"shall\". Change it to shall.\n2 findings in 1 requirement.\n"
        )
    );
}

#[test]
fn lint_finds_an_approved_requirement_with_no_source_line_and_skips_drafts_unless_all() {
    let run = lint(&["nosource.veral"]);
    assert_eq!(run.code, 1);
    assert_eq!(
        run.out,
        format!("nosource.veral:1: R-5: {NO_SOURCE}\n1 finding in 1 requirement.\n")
    );
    let all = lint(&["nosource.veral", "--all"]);
    assert_eq!(all.code, 1);
    assert_eq!(
        all.out,
        format!(
            "nosource.veral:1: R-5: {NO_SOURCE}\nnosource.veral:8: R-6: the sentence uses \"may\", {BANNED}\nnosource.veral:8: R-6: the obligation is \"may\", not \"shall\". Change it to shall.\nnosource.veral:8: R-6: {NO_SOURCE}\n4 findings in 2 requirements.\n"
        )
    );
}

#[test]
fn lint_on_faults_behaves_as_check_and_on_nothing_to_lint_is_not_a_pass() {
    let broken = lint(&["broken.veral"]);
    assert_eq!(broken.code, 1);
    assert_eq!(broken.out, "");
    assert!(
        broken.err.contains("error: unknown-field"),
        "stderr: {}",
        broken.err
    );
    let nothing = lint(&["draftonly.veral"]);
    assert_eq!(nothing.code, 1);
    assert_eq!(nothing.out, "");
    assert!(
        nothing.err.contains("no Requirement to lint"),
        "stderr: {}",
        nothing.err
    );
    let shape = veral_in(
        Path::new(ROOT),
        &["lint", "docs/first/schema.veral", "docs/first/first.veral"],
    );
    assert_eq!(shape.code, 2);
    assert!(shape.err.contains("veral lint needs"), "stderr: {}", shape.err);
}

/// `veral lint` on the lint schema that has an Outcome class (SPEC.md section 13, O30 to O33), with the terms file and these files.
fn lint_outcomes(args: &[&str]) -> Run {
    let mut all = vec!["lint", "outcome_schema.veral", "terms.veral"];
    all.extend_from_slice(args);
    veral_in(&Path::new(FIXTURES).join("lint"), &all)
}

const NOT_SERVED: &str = "the outcome is adopted, but no requirement serves it. Add a `serves` line for it to a requirement, or change its standing.";

#[test]
fn lint_an_adopted_outcome_that_no_requirement_serves_is_found_and_a_served_or_proposed_one_is_not() {
    // O-1 is adopted and served, O-2 is adopted and not served, O-3 is proposed and not served
    let run = lint_outcomes(&["outcome_unserved.veral"]);
    assert_eq!(run.code, 1);
    assert_eq!(
        run.out,
        format!(
            "outcome_unserved.veral:3: O-2: {NOT_SERVED}\n1 finding in 1 requirement and 2 adopted outcomes.\n"
        )
    );
    assert_eq!(run.err, "");
}

#[test]
fn lint_an_outcome_served_only_by_a_draft_requirement_is_served_and_the_finding_needs_no_all() {
    // a draft requirement counts as serving (the old check rule counted every requirement); no approved requirement is linted
    let run = lint_outcomes(&["outcome_draft_serves.veral"]);
    assert_eq!(
        (run.code, run.out.as_str(), run.err.as_str()),
        (0, "0 findings in 0 requirements and 1 adopted outcome.\n", "")
    );
}

#[test]
fn lint_with_no_requirement_to_look_at_still_reports_an_unserved_adopted_outcome() {
    let run = lint_outcomes(&["outcome_only.veral"]);
    assert_eq!(run.code, 1);
    assert_eq!(
        run.out,
        format!(
            "outcome_only.veral:1: O-1: {NOT_SERVED}\n1 finding in 0 requirements and 1 adopted outcome.\n"
        )
    );
}

#[test]
fn lint_with_no_approved_requirement_and_no_adopted_outcome_is_still_not_a_pass() {
    let run = lint_outcomes(&["outcome_nothing.veral"]);
    assert_eq!(run.code, 1);
    assert_eq!(run.out, "");
    assert!(run.err.contains("no Requirement to lint"), "stderr: {}", run.err);
}

/// `veral lint` on the named lint schema, with the terms file and these files.
fn lint_with_schema(schema: &str, args: &[&str]) -> Run {
    let mut all = vec!["lint", schema, "terms.veral"];
    all.extend_from_slice(args);
    veral_in(&Path::new(FIXTURES).join("lint"), &all)
}

#[test]
fn lint_without_outcome_standing_in_the_schema_looks_at_no_outcome_and_prints_the_short_count_line() {
    // O30: the outcome shape needs both `Outcome.standing` and `Requirement.serves`. Fails if the `standing` check is dropped
    // or the two checks are joined with `||`: the line would then be the long one.
    let run = lint_with_schema(
        "outcome_no_standing_schema.veral",
        &["clean.veral", "outcome_bare.veral"],
    );
    assert_eq!(
        (run.code, run.out.as_str(), run.err.as_str()),
        (0, "0 findings in 1 requirement.\n", "")
    );
}

#[test]
fn lint_without_requirement_serves_in_the_schema_looks_at_no_outcome_and_prints_the_short_count_line() {
    // O-1 is adopted and nothing could serve it. Fails if the `serves` check is dropped or the checks are joined with `||`:
    // the outcome would be found and the line would be the long one.
    let run = lint_with_schema(
        "outcome_no_serves_schema.veral",
        &["clean.veral", "outcome_only.veral"],
    );
    assert_eq!(
        (run.code, run.out.as_str(), run.err.as_str()),
        (0, "0 findings in 1 requirement.\n", "")
    );
}

#[test]
fn lint_gives_every_requirement_finding_before_any_outcome_finding() {
    // O33. The outcome is first in the file; fails if the outcome loop runs before the requirement loop.
    let run = lint_outcomes(&["outcome_finding_first.veral"]);
    assert_eq!(run.code, 1);
    assert_eq!(
        run.out,
        format!(
            "outcome_finding_first.veral:3: R-5: {NO_SOURCE}\noutcome_finding_first.veral:1: O-2: {NOT_SERVED}\n2 findings in 1 requirement and 1 adopted outcome.\n"
        )
    );
}

#[test]
fn lint_gives_the_requirement_finding_of_a_later_file_before_the_outcome_finding_of_an_earlier_one() {
    // O33, files in the order given. Fails if findings are given file by file, each file's outcomes after its requirements.
    let run = lint_outcomes(&["outcome_only.veral", "nosource.veral"]);
    assert_eq!(run.code, 1);
    assert_eq!(
        run.out,
        format!(
            "nosource.veral:1: R-5: {NO_SOURCE}\noutcome_only.veral:1: O-1: {NOT_SERVED}\n2 findings in 1 requirement and 1 adopted outcome.\n"
        )
    );
}

#[test]
fn lint_an_outcome_served_by_a_requirement_in_another_file_is_served_whichever_file_comes_first() {
    // O30. Fails if serving is looked for only in the outcome's own file, or only in the files seen so far.
    for files in [
        ["outcome_only.veral", "outcome_serves_elsewhere.veral"],
        ["outcome_serves_elsewhere.veral", "outcome_only.veral"],
    ] {
        let run = lint_outcomes(&files);
        assert_eq!(
            (run.code, run.out.as_str(), run.err.as_str()),
            (0, "0 findings in 1 requirement and 1 adopted outcome.\n", ""),
            "files: {files:?}"
        );
    }
}

#[test]
fn lint_with_the_outcome_shape_and_no_adopted_outcome_still_prints_the_long_count_line() {
    // O31: the long line depends on the schema, not on how many outcomes were found. Fails if it is printed only when K > 0.
    let run = lint_outcomes(&["clean.veral"]);
    assert_eq!(
        (run.code, run.out.as_str(), run.err.as_str()),
        (0, "0 findings in 1 requirement and 0 adopted outcomes.\n", "")
    );
}

#[test]
fn check_no_longer_refuses_an_adopted_outcome_that_nothing_serves() {
    let run = lint_outcomes_check(&["outcome_only.veral"]);
    assert_eq!(run.code, 0, "stderr: {}", run.err);
}

fn lint_outcomes_check(args: &[&str]) -> Run {
    let mut all = vec!["check", "outcome_schema.veral", "terms.veral"];
    all.extend_from_slice(args);
    veral_in(&Path::new(FIXTURES).join("lint"), &all)
}

#[test]
fn lint_help_says_that_voice_tense_and_one_thing_stay_a_human_review() {
    let run = veral_in(Path::new(ROOT), &["lint"]);
    assert_eq!(run.code, 2);
    assert!(run.err.contains("human review"), "stderr: {}", run.err);
}

// ---- dogfood: the binder spec ----

#[test]
fn the_toolchain_specs_emit_and_lint_runs_on_them() {
    let files = [
        "examples/schema.veral",
        "examples/people.veral",
        "examples/outcomes.veral",
        "specs/toolchain/binder.veral",
    ];
    let actual = emitted(
        Path::new(ROOT),
        files[0],
        &files[1..],
        Some("toolchain"),
        "dogfood",
    );
    assert!(json(&actual)["items"].as_array().expect("items").len() > 100);
    let mut args = vec!["lint"];
    args.extend_from_slice(&files);
    args.push("--all");
    let run = veral_in(Path::new(ROOT), &args);
    assert!(run.code == 0, "lint exited {}: {}{}", run.code, run.out, run.err);
    assert!(run.out.contains(" in "), "no count line: {}", run.out);
    // the result is kept for a reader of the test run: the target folder, not the source tree
    std::fs::write(scratch("dogfood-lint").join("lint.txt"), &run.out).expect("the lint result is kept");
}

// ---- hash scheme h2 (SPEC 12.2): the unhashed mark, sets and sequences, the rank ids ----

/// The ids of the items whose hash differs between two emits.
fn moved(original: &Value, changed: &Value) -> Vec<(String, String)> {
    hashes(original)
        .into_iter()
        .zip(hashes(changed))
        .filter(|(before, after)| before.2 != after.2)
        .map(|(before, _)| (before.0, before.1))
        .collect()
}

/// R-1 of the worked example has `title`, `status` and `owner`; the three are `unhashed` in `examples/schema.veral`.
#[test]
fn h2_a_change_to_an_unhashed_field_moves_no_hash_and_not_the_digest() {
    let edits: [(&str, &'static str, &'static str); 4] = [
        (
            "title",
            "    title      Passwords are stored safely\n",
            "    title      Passwords are kept safely\n",
        ),
        (
            "status",
            "    status     approved\n    owner",
            "    status     draft\n    owner",
        ),
        (
            "owner",
            "    owner      Security team\n",
            "    owner      Security group\n",
        ),
        (
            "approved_by",
            "    owner      Security team\n",
            "    owner      Security team\n    approved_by Placeholder name\n",
        ),
    ];
    for (name, from, to) in edits {
        let dir = workspace(&format!("unhashed-{name}"));
        let original = emit_workspace(&dir, &DATA);
        edit(&dir, "password-reset.veral", replace_once(from, to));
        let changed = emit_workspace(&dir, &DATA);
        assert_eq!(hashes(&original), hashes(&changed), "{name} moved an item hash");
        assert_eq!(original["digest"], changed["digest"], "{name} moved the digest");
        assert_ne!(
            item(&original, "Requirement", "R-1")["fields"],
            item(&changed, "Requirement", "R-1")["fields"],
            "{name} stays in fields, so readers see the change"
        );
    }
}

#[test]
fn h2_a_change_to_an_unmarked_field_still_moves_exactly_one_hash_and_the_digest() {
    let dir = workspace("unmarked-edit");
    let original = emit_workspace(&dir, &DATA);
    edit(
        &dir,
        "password-reset.veral",
        replace_once(
            "    response   store each password as a salted hash.\n",
            "    response   store each password as a salted digest.\n",
        ),
    );
    let changed = emit_workspace(&dir, &DATA);
    assert_eq!(
        moved(&original, &changed),
        vec![("Requirement".to_string(), "R-1".to_string())]
    );
    assert_ne!(original["digest"], changed["digest"]);
}

#[test]
fn h2_swapping_two_uses_lines_moves_no_hash_and_swapping_two_then_lines_moves_one() {
    let dir = workspace("swap-uses");
    let original = emit_workspace(&dir, &DATA);
    edit(
        &dir,
        "password-reset.veral",
        replace_once(
            "    uses       reset-link\n    uses       account\n",
            "    uses       account\n    uses       reset-link\n",
        ),
    );
    let changed = emit_workspace(&dir, &DATA);
    assert_eq!(
        hashes(&original),
        hashes(&changed),
        "a reference set has no order"
    );
    assert_eq!(original["digest"], changed["digest"]);
    assert_ne!(
        item(&original, "Requirement", "R-5")["fields"],
        item(&changed, "Requirement", "R-5")["fields"],
        "the fields keep the written order"
    );

    let dir = workspace("swap-then");
    let original = emit_workspace(&dir, &DATA);
    edit(
        &dir,
        "password-reset.veral",
        replace_once(
            "    then       An email with a reset link is sent to that address.\n    then       The link stops working one hour later.\n",
            "    then       The link stops working one hour later.\n    then       An email with a reset link is sent to that address.\n",
        ),
    );
    let changed = emit_workspace(&dir, &DATA);
    assert_eq!(
        moved(&original, &changed),
        vec![("Scenario".to_string(), "S-1".to_string())],
        "text lines are a sequence"
    );
    assert_ne!(original["digest"], changed["digest"]);
}

#[test]
fn h2_the_ids_of_one_tier_have_no_order_and_an_id_in_another_tier_moves_the_hash() {
    let rank_of = |name: &str, tiers: Option<&'static str>| {
        let dir = workspace(name);
        if let Some(tiers) = tiers {
            edit(
                &dir,
                "outcomes.veral",
                replace_once("    1  O-1\n    2  O-2", tiers),
            );
        }
        let value = emit_workspace(&dir, &DATA);
        item(&value, "rank", "Outcome")["hash"].clone()
    };
    let one_tier = rank_of("rank-a", Some("    1  O-1  O-2"));
    assert_eq!(one_tier, rank_of("rank-b", Some("    1  O-2  O-1")));
    let two_tiers = rank_of("rank-c", None);
    assert_ne!(one_tier, two_tiers, "an id in another tier moves the hash");
    assert_ne!(
        rank_of("rank-d", Some("    1  O-2\n    2  O-1")),
        two_tiers,
        "swapping two ids between tiers moves the hash"
    );
}

#[test]
fn h2_swapping_two_field_declarations_in_the_schema_moves_the_item_hashes() {
    let dir = workspace("schema-order");
    let original = emit_workspace(&dir, &DATA);
    edit(
        &dir,
        "schema.veral",
        replace_once(
            "    system       Term\n    obligation   Obligation\n",
            "    obligation   Obligation\n    system       Term\n",
        ),
    );
    let changed = emit_workspace(&dir, &DATA);
    assert_ne!(
        item(&original, "Requirement", "R-2")["hash"],
        item(&changed, "Requirement", "R-2")["hash"],
        "the schema's declared order is the hash order"
    );
}

#[test]
fn h2_an_unhashed_field_is_still_checked_and_a_marked_id_or_second_mark_is_refused() {
    let dir = workspace("unhashed-checked");
    edit(
        &dir,
        "password-reset.veral",
        replace_once(
            "    status     approved\n    owner",
            "    status     nonsense\n    owner",
        ),
    );
    let run = veral_in(
        &dir,
        &[
            "check",
            "schema.veral",
            "people.veral",
            "outcomes.veral",
            "password-reset.veral",
        ],
    );
    assert_eq!(run.code, 1, "{}", run.err);
    assert!(run.err.contains("unknown-value"), "stderr: {}", run.err);

    let dir = scratch("unhashed-schema");
    for (schema, sentence) in [
        (
            "class Item\n    id      identifier\n    size    text unhashed unhashed\n",
            "`unhashed` is written once at most.",
        ),
        (
            "class Item\n    id      identifier unhashed\n",
            "The field `id` is always in the hash and takes no `unhashed`.",
        ),
        (
            "class Item\n    id      identifier\n    size    text unhashed extra\n",
            "Nothing may follow `unhashed`.",
        ),
    ] {
        std::fs::write(dir.join("s.veral"), schema).expect("a schema");
        std::fs::write(dir.join("d.veral"), "Item a\n").expect("data");
        let run = veral_in(&dir, &["check", "s.veral", "d.veral"]);
        assert_eq!(run.code, 1, "{schema}: {}", run.err);
        assert!(run.err.contains(sentence), "want `{sentence}` in {}", run.err);
    }
}

/// SPEC 3.1: the word `unhashed` is not reserved; as a data value it is a value, not a mark.
#[test]
fn h2_the_data_value_unhashed_is_a_value_and_moves_the_hash() {
    let dir = scratch("unhashed-value");
    std::fs::write(
        dir.join("s.veral"),
        "class Item\n    id      identifier\n    size    text\n",
    )
    .expect("a schema");
    let mut emitted = Vec::new();
    for value in ["unhashed", "placeholder"] {
        std::fs::write(dir.join("d.veral"), format!("Item a\n    size  {value}\n")).expect("data");
        let check = veral_in(&dir, &["check", "s.veral", "d.veral"]);
        assert_eq!(check.code, 0, "{value}: {}", check.err);
        let out = dir.join(format!("{value}.json"));
        let run = emit_to(&dir, "s.veral", &["d.veral"], &out, None);
        assert_eq!(run.code, 0, "{value}: {}", run.err);
        emitted.push(json(&text(&out)));
    }
    let fields = item(&emitted[0], "Item", "a")["fields"].to_string();
    assert!(fields.contains("unhashed"), "the value is in fields: {fields}");
    assert_ne!(
        item(&emitted[0], "Item", "a")["hash"],
        item(&emitted[1], "Item", "a")["hash"],
        "the value `unhashed` is hashed like any other value"
    );
}

#[test]
fn h2_a_spec_named_underscore_is_refused_because_it_reads_as_no_spec() {
    let dir = workspace("spec-underscore");
    let out = dir.join("spec.json");
    std::fs::write(&out, OLD_EMIT).expect("an older file");
    let run = emit_to(&dir, "schema.veral", &DATA, &out, Some("_"));
    assert_eq!(run.code, 2, "stderr: {}", run.err);
    assert!(run.err.contains("--spec `_`"), "stderr: {}", run.err);
    assert!(run.err.contains("no spec"), "stderr: {}", run.err);
    assert!(!out.exists(), "the older file is still there");
}
