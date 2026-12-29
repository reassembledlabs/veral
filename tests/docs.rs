//! The user guide in `docs/` and the examples under `examples/`: every example set passes `veral check`, every error message
//! quoted in the guide is a real run pinned by an `.out` file, and every quoted block in the guide is a piece of a real file or
//! a real run. The guide and the examples cannot drift from the program without a test failing. The prose around the quoted
//! blocks is not tested.
//!
//! Every fenced block in the guide, in `README.md` and in the example READMEs carries a tag that says what it is:
//! - `veral <file>`: a verbatim piece of that one `.veral` file (the path is from the `veral-core/` folder);
//! - `output <file>`: a verbatim piece of that one pinned output (an `.out`, `.check.txt` or `.show.txt` file);
//! - `sh <folder> [<pinned file>]`: commands that start with `veral`, run in that folder; with a pinned file, the one command
//!   must print exactly that file;
//! - `shell` (a command that is not `veral`) and `text` (an illustration): not checked.
//!
//! Every why, evidence and waiver of the examples and the error cases is a `SAMPLE:` text or a `TODO(someone)` placeholder,
//! never a reason. Every link of the guide goes to a file (and a heading) that exists.
use std::path::{Path, PathBuf};
use std::process::Command;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/veral-core");

struct Run {
    code: i32,
    out: String,
    err: String,
}

/// Runs the built program in `dir`; a program that cannot start (or a folder that is missing) is a run with code -1.
fn run_in(dir: &Path, args: &[&str]) -> Run {
    match Command::new(env!("CARGO_BIN_EXE_veral"))
        .args(args)
        .current_dir(dir)
        .output()
    {
        Ok(output) => Run {
            code: output.status.code().unwrap_or(-2),
            out: String::from_utf8_lossy(&output.stdout).into_owned(),
            err: String::from_utf8_lossy(&output.stderr).into_owned(),
        },
        Err(error) => Run {
            code: -1,
            out: String::new(),
            err: format!("cannot run in {}: {error}", dir.display()),
        },
    }
}

fn path(relative: &str) -> PathBuf {
    Path::new(ROOT).join(relative)
}

/// The text of a file, empty when the file is missing (so a missing pinned file is a mismatch that prints the actual text).
fn read_or_empty(file: &Path) -> String {
    std::fs::read_to_string(file).unwrap_or_default()
}

/// Every file under `dir` (all depths, sorted) whose name ends with `suffix`.
fn files_under(dir: &Path, suffix: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return found;
    };
    let mut entries: Vec<PathBuf> = entries.map(|entry| entry.expect("an entry").path()).collect();
    entries.sort();
    for entry in entries {
        if entry.is_dir() {
            found.extend(files_under(&entry, suffix));
        } else if entry
            .file_name()
            .is_some_and(|name| name.to_string_lossy().ends_with(suffix))
        {
            found.push(entry);
        }
    }
    found
}

// ---- the example sets ----

struct Set {
    dir: &'static str,
    schema: &'static str,
    files: &'static [&'static str],
    check: &'static str,
    show: &'static str,
}

const SETS: &[Set] = &[
    Set {
        dir: "examples",
        schema: "schema.veral",
        files: &["people.veral", "outcomes.veral", "password-reset.veral"],
        check: "password-reset.check.txt",
        show: "password-reset.show.txt",
    },
    Set {
        dir: "examples/bookmarks",
        schema: "../schema.veral",
        files: &["people.veral", "outcomes.veral", "requirements.veral"],
        check: "expected.check.txt",
        show: "expected.show.txt",
    },
    Set {
        dir: "examples/cli-tool",
        schema: "../schema.veral",
        files: &["people.veral", "outcomes.veral", "requirements.veral"],
        check: "expected.check.txt",
        show: "expected.show.txt",
    },
];

fn run_set(set: &Set, verb: &str) -> Run {
    let mut args = vec![verb, set.schema];
    args.extend(set.files);
    run_in(&path(set.dir), &args)
}

#[test]
fn each_example_set_passes_check_and_its_show_output_is_pinned() {
    let mut problems = Vec::new();
    for set in SETS {
        let check = run_set(set, "check");
        let pinned = read_or_empty(&path(set.dir).join(set.check));
        if check.code != 0 || check.out != pinned {
            problems.push(format!(
                "=== {}/{} (check exited {}) ===\n{}{}",
                set.dir, set.check, check.code, check.out, check.err
            ));
        }
        let show = run_set(set, "show");
        let pinned = read_or_empty(&path(set.dir).join(set.show));
        if show.code != 0 || show.out != pinned {
            problems.push(format!(
                "=== {}/{} (show exited {}) ===\n{}{}",
                set.dir, set.show, show.code, show.out, show.err
            ));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn each_new_example_has_a_readme_and_no_copy_of_the_schema() {
    for set in &SETS[1..] {
        let folder = path(set.dir);
        assert!(folder.join("README.md").is_file(), "{}: no README.md", set.dir);
        assert!(
            !folder.join("schema.veral").exists(),
            "{}: the schema is the shared ../schema.veral",
            set.dir
        );
    }
}

fn example_text() -> String {
    let mut text = String::new();
    for set in SETS {
        for file in set.files {
            text.push_str(&read_or_empty(&path(set.dir).join(file)));
            text.push('\n');
        }
        for pinned in [set.check, set.show] {
            text.push_str(&read_or_empty(&path(set.dir).join(pinned)));
            text.push('\n');
        }
    }
    text
}

fn has_line_starting(text: &str, start: &str) -> bool {
    text.lines().any(|line| line.starts_with(start))
}

/// The value of a field line `    field  value`: its second word.
fn line_value(line: &str) -> &str {
    line.split_whitespace().nth(1).unwrap_or("")
}

#[test]
fn the_examples_together_show_every_value_and_field_of_the_shipped_schema() {
    let text = example_text();
    let mut missing = Vec::new();
    let values = [
        (
            "standing",
            ["unwritten", "proposed", "held", "adopted", "retired"].as_slice(),
        ),
        ("written_by", ["human", "agent"].as_slice()),
        (
            "pattern",
            ["ubiquitous", "event", "state", "unwanted", "optional", "complex"].as_slice(),
        ),
        ("status", ["draft", "approved", "retired"].as_slice()),
        (
            "kind",
            ["thing", "state", "event", "action", "relation"].as_slice(),
        ),
        ("obligation", ["shall", "should", "may"].as_slice()),
    ];
    for (field, list) in values {
        for value in list {
            let wanted =
                |line: &&str| line.starts_with(&format!("    {field} ")) && line_value(line) == *value;
            if !text.lines().any(|line| wanted(&line)) {
                missing.push(format!("{field} {value}"));
            }
        }
    }
    for field in [
        "title",
        "owner",
        "approved_by",
        "approved_at",
        "source",
        "waiver",
        "given",
        "broader",
        "see_also",
        "uses",
        "serves",
        "adopted_by",
        "evidence",
        "verifies",
        "when",
        "then",
        "while",
        "if",
        "where",
        "response",
        "system",
        "word",
        "meaning",
        "role",
        "why",
    ] {
        if !has_line_starting(&text, &format!("    {field} ")) {
            missing.push(format!("a `{field}` line"));
        }
    }
    for (word, name) in [
        (" tier ", "a tier in show"),
        ("provisional", "provisional"),
        ("unranked", "unranked"),
        ("Outcome by standing:", "the summary line"),
        ("rank Outcome\n", "a rank block"),
    ] {
        if !text.contains(word) {
            missing.push(name.to_string());
        }
    }
    if !text
        .lines()
        .any(|line| line.starts_with("        ") && !line.trim().is_empty())
    {
        missing.push("a continuation line".to_string());
    }
    if !has_line_starting(&text, "#") || !has_line_starting(&text, "    #") {
        missing.push("a comment at depth 0 and at depth 4".to_string());
    }
    assert!(missing.is_empty(), "the examples show none of: {missing:?}");
}

/// True when the data holds a block of `class` with a line `    field  value`.
fn has_instance(text: &str, class: &str, field: &str, value: &str) -> bool {
    let mut current = "";
    for line in text.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with(' ') {
            let mut words = line.split_whitespace();
            if current == class && words.next() == Some(field) && words.next() == Some(value) {
                return true;
            }
        } else {
            current = line.split_whitespace().next().unwrap_or("");
        }
    }
    false
}

#[test]
fn the_examples_exercise_the_condition_of_every_rule_of_the_shipped_schema() {
    let schema = read_or_empty(&path("examples/schema.veral"));
    let text = example_text();
    let mut rules = 0;
    let mut missing = Vec::new();
    for line in schema.lines().filter(|line| line.starts_with("rule ")) {
        rules += 1;
        let words: Vec<&str> = line.split_whitespace().collect();
        let (class, field, value) = (words[1].trim_end_matches(':'), words[3], words[5]);
        if !has_instance(&text, class, field, value) {
            missing.push(line.to_string());
        }
    }
    assert!(rules >= 8, "the test found only {rules} rules");
    for form in [
        "then referenced by",
        "then every",
        "not placeholder",
        " not empty",
        " empty",
    ] {
        assert!(
            schema
                .lines()
                .any(|line| line.starts_with("rule ") && line.contains(form)),
            "the shipped schema has no rule of the form `{form}`"
        );
    }
    for declaration in ["slots ", "summary ", "rank "] {
        assert!(
            has_line_starting(&schema, declaration),
            "the shipped schema has no `{declaration}` declaration"
        );
    }
    assert!(missing.is_empty(), "no example has the condition of: {missing:?}");
}

#[test]
fn the_rank_blocks_of_the_examples_show_a_gap_in_the_tiers_and_two_outcomes_in_one_tier() {
    let mut gap = false;
    let mut equal = false;
    for set in SETS {
        let text = read_or_empty(&path(set.dir).join("outcomes.veral"));
        let mut tiers = Vec::new();
        for line in text.lines().filter(|line| line.starts_with("    ")) {
            let words: Vec<&str> = line.split_whitespace().collect();
            if let Some(Ok(number)) = words.first().map(|word| word.parse::<u32>()) {
                tiers.push(number);
                equal |= words.len() >= 3;
            }
        }
        gap |= tiers.windows(2).any(|pair| pair[1] > pair[0] + 1);
    }
    assert!(gap, "no example has a gap in its tier numbers");
    assert!(equal, "no example has two outcomes in one tier");
}

// ---- whys ----

/// A schema (a file with `class` declarations) declares the fields `why`, `evidence` and `waiver`; it holds no reason.
fn is_schema(text: &str) -> bool {
    text.lines().any(|line| line.starts_with("class "))
}

/// The first non-empty text of the field on line `index`: the rest of the line, or else the first continuation line.
fn field_text(lines: &[&str], index: usize, field: &str) -> Option<String> {
    let rest = lines[index].strip_prefix(&format!("    {field}"))?;
    if !rest.is_empty() && !rest.starts_with(' ') {
        return None;
    }
    if !rest.trim().is_empty() {
        return Some(rest.trim().to_string());
    }
    lines[index + 1..]
        .iter()
        .take_while(|line| line.starts_with("        ") || line.trim().is_empty())
        .find(|line| !line.trim().is_empty())
        .map(|line| line.trim().to_string())
}

#[test]
fn every_why_evidence_and_waiver_in_the_examples_and_the_error_cases_is_a_sample_or_a_placeholder() {
    let mut found = 0;
    for dir in ["examples", "docs"] {
        for file in files_under(&path(dir), ".veral") {
            let text = read_or_empty(&file);
            if is_schema(&text) {
                continue;
            }
            let lines: Vec<&str> = text.lines().collect();
            for index in 0..lines.len() {
                for field in ["why", "evidence", "waiver"] {
                    let Some(value) = field_text(&lines, index, field) else {
                        let empty = lines[index].starts_with(&format!("    {field} "))
                            || lines[index] == format!("    {field}");
                        assert!(
                            !empty,
                            "{}: a `{field}` with no text: {}",
                            file.display(),
                            lines[index]
                        );
                        continue;
                    };
                    found += 1;
                    assert!(
                        value.starts_with("SAMPLE:") || value.starts_with("TODO(someone)"),
                        "{}: a `{field}` that is not a SAMPLE or a TODO(someone) placeholder: {}",
                        file.display(),
                        lines[index]
                    );
                }
            }
        }
    }
    assert!(found >= 25, "the test found only {found} lines");
}

// ---- the first file of the guide ----

#[test]
fn the_first_file_of_the_guide_passes() {
    let run = run_in(&path("docs/first"), &["check", "schema.veral", "first.veral"]);
    let pinned = read_or_empty(&path("docs/first/first.out"));
    assert_eq!(run.code, 0, "{}{}", run.out, run.err);
    assert_eq!(run.out, pinned, "=== docs/first/first.out ===\n{}", run.out);
}

// ---- the error cases ----

struct Case {
    name: &'static str,
    args: &'static [&'static str],
    code: i32,
}

const SHIPPED: &str = "../../examples/schema.veral";

const CASES: &[Case] = &[
    Case {
        name: "data-faults",
        args: &["check", SHIPPED, "base.veral", "data-faults.veral"],
        code: 1,
    },
    Case {
        name: "rank-faults",
        args: &["check", SHIPPED, "rank-faults.veral"],
        code: 1,
    },
    Case {
        name: "rank-blocks",
        args: &["check", SHIPPED, "rank-blocks.veral"],
        code: 1,
    },
    Case {
        name: "syntax-header",
        args: &["check", SHIPPED, "base.veral", "syntax-header.veral"],
        code: 1,
    },
    Case {
        name: "syntax-value",
        args: &["check", SHIPPED, "base.veral", "syntax-value.veral"],
        code: 1,
    },
    Case {
        name: "syntax-orphan",
        args: &["check", SHIPPED, "base.veral", "syntax-orphan.veral"],
        code: 1,
    },
    Case {
        name: "schema-faults",
        args: &["check", "schema-faults.veral", "schema-data.veral"],
        code: 1,
    },
    Case {
        name: "schema-slots",
        args: &["check", "schema-slots.veral", "schema-data.veral"],
        code: 1,
    },
    Case {
        name: "schema-rank",
        args: &["check", "schema-rank.veral", "schema-data.veral"],
        code: 1,
    },
    Case {
        name: "schema-syntax",
        args: &["check", "schema-syntax.veral", "schema-data.veral"],
        code: 1,
    },
    Case {
        name: "show-schema",
        args: &["show", "../first/schema.veral", "../first/first.veral"],
        code: 2,
    },
    Case {
        name: "show-nothing",
        args: &["show", SHIPPED, "show-empty.veral"],
        code: 1,
    },
    Case {
        name: "no-items",
        args: &["check", SHIPPED, "no-items.veral"],
        code: 2,
    },
    Case {
        name: "bad-args",
        args: &["check", SHIPPED],
        code: 2,
    },
];

#[test]
fn each_error_case_prints_exactly_its_pinned_out_file() {
    let folder = path("docs/errors");
    let mut problems = Vec::new();
    for case in CASES {
        let run = run_in(&folder, case.args);
        let printed = format!("{}{}", run.out, run.err);
        let pinned = read_or_empty(&folder.join(format!("{}.out", case.name)));
        if run.code != case.code || printed != pinned {
            problems.push(format!(
                "=== {}.out (exit {}, want {}) ===\n{printed}",
                case.name, run.code, case.code
            ));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn no_out_file_is_without_a_case() {
    let names: Vec<&str> = CASES.iter().map(|case| case.name).collect();
    for out in files_under(&path("docs/errors"), ".out") {
        let stem = out.file_stem().expect("a name").to_string_lossy().into_owned();
        assert!(
            names.contains(&stem.as_str()),
            "{}: no case runs this output",
            out.display()
        );
    }
}

// ---- the fenced blocks of the guide ----

struct Fence {
    file: String,
    kind: String,
    args: Vec<String>,
    text: String,
}

fn fences_of(file: &Path) -> Vec<Fence> {
    let name = file.strip_prefix(ROOT).unwrap_or(file).display().to_string();
    let text = read_or_empty(file);
    let mut found = Vec::new();
    let mut open: Option<(String, Vec<&str>)> = None;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("```") {
            match open.take() {
                Some((tag, lines)) => {
                    let mut words = tag.split_whitespace().map(str::to_string);
                    found.push(Fence {
                        file: name.clone(),
                        kind: words.next().unwrap_or_default(),
                        args: words.collect(),
                        text: lines.join("\n"),
                    });
                }
                None => open = Some((rest.trim().to_string(), Vec::new())),
            }
        } else if let Some((_, lines)) = open.as_mut() {
            lines.push(line);
        }
    }
    assert!(open.is_none(), "{name}: a block is never closed");
    found
}

/// The guide, the READMEs of the examples, and the README of the crate.
fn guide_files() -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = files_under(&path("docs"), ".md");
    files.extend(files_under(&path("examples"), ".md"));
    files.push(path("README.md"));
    files
}

fn all_fences() -> Vec<Fence> {
    guide_files().iter().flat_map(|file| fences_of(file)).collect()
}

#[test]
fn every_fence_of_the_guide_has_a_tag_that_says_what_it_quotes() {
    let mut problems = Vec::new();
    for fence in all_fences() {
        let needs = match fence.kind.as_str() {
            "veral" | "output" | "sh" => 1,
            "shell" | "text" => 0,
            other => {
                problems.push(format!(
                    "{}: a block tagged `{other}`:\n{}",
                    fence.file, fence.text
                ));
                continue;
            }
        };
        if fence.args.len() < needs {
            problems.push(format!(
                "{}: a `{}` block with no file:\n{}",
                fence.file, fence.kind, fence.text
            ));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n---\n"));
}

/// Checks each fence of `kind` against the one file its tag names; returns the problems and how many it checked.
fn check_quotes(kind: &str) -> (Vec<String>, usize) {
    let mut problems = Vec::new();
    let mut count = 0;
    for fence in all_fences().iter().filter(|fence| fence.kind == kind) {
        count += 1;
        let Some(file) = fence.args.first() else {
            continue;
        };
        let source = read_or_empty(&path(file));
        if fence.text.trim().is_empty() || !source.contains(&fence.text) {
            problems.push(format!("{}: not a part of {file}:\n{}", fence.file, fence.text));
        }
    }
    (problems, count)
}

#[test]
fn every_output_block_of_the_guide_is_a_part_of_the_pinned_output_it_names() {
    let (problems, count) = check_quotes("output");
    assert!(count >= 25, "the guide quotes only {count} output blocks");
    assert!(problems.is_empty(), "{}", problems.join("\n---\n"));
}

#[test]
fn every_veral_block_of_the_guide_is_a_part_of_the_file_it_names() {
    let (problems, count) = check_quotes("veral");
    assert!(count >= 30, "the guide quotes only {count} veral blocks");
    assert!(problems.is_empty(), "{}", problems.join("\n---\n"));
}

#[test]
fn every_sh_block_of_the_guide_runs_and_prints_its_pinned_output() {
    let mut problems = Vec::new();
    let mut count = 0;
    for fence in all_fences().iter().filter(|fence| fence.kind == "sh") {
        count += 1;
        let dir = path(&fence.args[0]);
        let pinned = fence.args.get(1).map(|file| read_or_empty(&dir.join(file)));
        let commands: Vec<&str> = fence
            .text
            .lines()
            .filter(|line| !line.trim().is_empty())
            .collect();
        if pinned.is_some() && commands.len() != 1 {
            problems.push(format!(
                "{}: a pinned block has one command:\n{}",
                fence.file, fence.text
            ));
            continue;
        }
        for command in commands {
            let words: Vec<&str> = command.split_whitespace().collect();
            if words.first() != Some(&"veral") {
                problems.push(format!(
                    "{}: a `sh` command that is not `veral`: {command}",
                    fence.file
                ));
                continue;
            }
            let run = run_in(&dir, &words[1..]);
            if run.code != 0 || pinned.as_ref().is_some_and(|want| *want != run.out) {
                problems.push(format!(
                    "{}: `{command}` in {} exited {} and printed:\n{}{}",
                    fence.file, fence.args[0], run.code, run.out, run.err
                ));
            }
        }
    }
    assert!(count >= 6, "the guide has only {count} sh blocks");
    assert!(problems.is_empty(), "{}", problems.join("\n---\n"));
}

#[test]
fn the_errors_chapter_quotes_each_error_code_and_each_out_file() {
    let chapter: Vec<Fence> = fences_of(&path("docs/09-errors.md"))
        .into_iter()
        .filter(|fence| fence.kind == "output")
        .collect();
    for code in [
        "unknown-field",
        "unknown-term",
        "bad-id",
        "rule-failed",
        "unknown-value",
        "missing-field",
        "repeated-field",
        "unknown-class",
        "syntax",
    ] {
        let want = format!("error: {code}");
        assert!(
            chapter.iter().any(|fence| fence.text.contains(&want)),
            "the errors chapter quotes no `{want}`"
        );
    }
    for out in files_under(&path("docs/errors"), ".out") {
        let name = out.file_name().expect("a name").to_string_lossy().into_owned();
        assert!(
            chapter
                .iter()
                .any(|fence| fence.args.first().is_some_and(|file| file.ends_with(&name))),
            "no block of the errors chapter comes from {name}"
        );
    }
}

// ---- the links ----

/// The anchor GitHub gives a heading: lower case, spaces as `-`, only letters, digits, `-` and `_`.
fn slug(heading: &str) -> String {
    heading
        .trim()
        .to_lowercase()
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            c if c.is_alphanumeric() || c == '-' || c == '_' => Some(c),
            _ => None,
        })
        .collect()
}

fn anchors_of(file: &Path) -> Vec<String> {
    read_or_empty(file)
        .lines()
        .filter(|line| line.starts_with('#'))
        .map(|line| slug(line.trim_start_matches('#')))
        .collect()
}

/// The targets of the Markdown links `[text](target)` of a file, outside its fenced blocks.
fn links_of(file: &Path) -> Vec<String> {
    let mut targets = Vec::new();
    let mut fenced = false;
    for line in read_or_empty(file).lines() {
        if line.starts_with("```") {
            fenced = !fenced;
        } else if !fenced {
            for piece in line.split("](").skip(1) {
                if let Some((target, _)) = piece.split_once(')') {
                    targets.push(target.to_string());
                }
            }
        }
    }
    targets
}

#[test]
fn every_link_of_the_guide_goes_to_a_file_and_a_heading_that_exist() {
    let mut problems = Vec::new();
    let mut count = 0;
    let mut files = guide_files();
    for name in ["README.md", "docs/evaluating.md", "veral-verify/README.md"] {
        let page = path("..").join(name);
        assert!(page.is_file(), "missing {name}");
        files.push(page);
    }
    for file in files {
        for target in links_of(&file) {
            if target.starts_with("http") {
                continue;
            }
            count += 1;
            let (name, anchor) = target.split_once('#').unwrap_or((target.as_str(), ""));
            let linked = if name.is_empty() {
                file.clone()
            } else {
                file.parent().expect("a folder").join(name)
            };
            let shown = file.strip_prefix(ROOT).unwrap_or(&file).display().to_string();
            if !linked.exists() {
                problems.push(format!("{shown}: the link `{target}` goes to no file"));
            } else if !anchor.is_empty() && !anchors_of(&linked).iter().any(|found| found == anchor) {
                problems.push(format!("{shown}: the link `{target}` goes to no heading"));
            }
        }
    }
    assert!(count >= 40, "the test found only {count} links");
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

// ---- the index ----

#[test]
fn the_index_links_every_chapter_and_the_readme_links_the_index() {
    let index = read_or_empty(&path("docs/README.md"));
    for chapter in files_under(&path("docs"), ".md") {
        let name = chapter
            .file_name()
            .expect("a name")
            .to_string_lossy()
            .into_owned();
        if name != "README.md" {
            assert!(
                index.contains(&format!("]({name})")),
                "docs/README.md does not link {name}"
            );
        }
    }
    assert!(
        files_under(&path("docs"), ".md").len() >= 11,
        "the guide has fewer than ten chapters and an index"
    );
    let readme = read_or_empty(&path("README.md"));
    assert!(
        readme.contains("](docs/README.md)"),
        "README.md does not link docs/README.md"
    );
}
