//! The commands `accept`, `accept-harness`, `verify`, `fingerprint` and `red check` through the program, with their exit codes (0,
//! 1 for a finding in strict mode or an orphan, 2 for a refusal) and their output (R-29, R-30, R-60, R-78, R-126, R-137, R-144,
//! R-148, R-153, R-209).
#![cfg(unix)]
#[path = "../veral-verify/tests/common/mod.rs"]
mod common;

use common::Scratch;
use common::project::{Project, pass};
use serde_json::{Value, json};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const NAME: &str = "Placeholder Person";

fn run(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_veral"))
        .args(arguments)
        .output()
        .expect("the program runs")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).to_string()
}

fn path(project: &Project, relative: &str) -> String {
    project.path(relative).display().to_string()
}

fn accept_args(project: &Project, green: &str, kind: &str) -> Vec<String> {
    vec![
        "accept".into(),
        project.config().display().to_string(),
        "root-a".into(),
        project.spec_json().display().to_string(),
        "S-1".into(),
        path(project, "locks"),
        path(project, "records"),
        project.record(green).display().to_string(),
        kind.into(),
        "--by".into(),
        NAME.into(),
    ]
}

fn accept_harness_args(project: &Project, green: &str) -> Vec<String> {
    vec![
        "accept-harness".into(),
        project.config().display().to_string(),
        "root-a".into(),
        project.spec_json().display().to_string(),
        path(project, "locks"),
        path(project, "records"),
        project.record(green).display().to_string(),
    ]
}

fn verify_args(project: &Project, extra: &[&str]) -> Vec<String> {
    let mut arguments: Vec<String> = vec![
        "verify".into(),
        project.config().display().to_string(),
        project.spec_json().display().to_string(),
        path(project, "records"),
        path(project, "locks"),
        path(project, "verdict.txt"),
    ];
    arguments.extend(extra.iter().map(ToString::to_string));
    arguments
}

fn call(arguments: &[String]) -> Output {
    let borrowed: Vec<&str> = arguments.iter().map(String::as_str).collect();
    run(&borrowed)
}

fn with(arguments: &[String], extra: &[&str]) -> Vec<String> {
    let mut all = arguments.to_vec();
    all.extend(extra.iter().map(ToString::to_string));
    all
}

/// The refusal of a command: exit 2, nothing on standard output, and the text on standard error.
fn refusal_of(output: &Output) -> String {
    assert_eq!(output.status.code(), Some(2), "{}", text(&output.stderr));
    assert!(output.stdout.is_empty(), "nothing on standard output");
    text(&output.stderr)
}

fn done(output: &Output) {
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
}

fn events(project: &Project) -> Vec<Value> {
    project
        .bind_file("events")
        .lines()
        .map(|line| serde_json::from_str(line).expect("an event line"))
        .collect()
}

#[test]
fn r126_accept_records_the_name_given_by_by_whatever_it_is() {
    let mut project = Project::build(&[("root-a", "existing")]);
    let green = project.green();
    done(&call(&accept_args(&project, &green, "none")));
    assert!(
        project
            .bind_file("lock")
            .contains("\"accepted_by\":\"Placeholder Person\""),
        "{}",
        project.bind_file("lock")
    );
    assert_eq!(events(&project)[0]["accepted_by"], json!(NAME));
}

#[test]
fn r209_each_acceptance_event_lists_the_run_id_of_each_record_it_used_and_format_minor_1() {
    let mut project = Project::build(&[("root-a", "existing")]);
    let green = project.green();
    done(&call(&accept_args(&project, &green, "none")));
    let again = project.green();
    done(&call(&with(
        &accept_harness_args(&project, &again),
        &["--by", NAME],
    )));
    let events = events(&project);
    assert_eq!(events[0]["run_ids"], json!([green]));
    assert_eq!(events[0]["format_minor"], json!(1));
    assert_eq!(events[1]["run_ids"], json!([again]), "a harness accept too");
    assert_eq!(events[1]["format_minor"], json!(1));
}

#[test]
fn r126_a_by_of_only_spaces_is_refused_and_writes_nothing() {
    let mut project = Project::build(&[("root-a", "existing")]);
    let green = project.green();
    let mut accept = accept_args(&project, &green, "none");
    accept.truncate(accept.len() - 2);
    for name in ["   ", "\t ", ""] {
        for command in [&accept, &accept_harness_args(&project, &green)] {
            let message = refusal_of(&call(&with(command, &["--by", name])));
            assert!(message.contains("--by holds no name"), "{name:?}: {message}");
        }
    }
    assert_eq!(project.bind_file("lock"), "", "nothing was written");
    assert_eq!(project.bind_file("events"), "");
}

#[test]
fn r60_a_changed_requirement_needs_an_approval_reference_and_the_event_holds_it() {
    let mut project = Project::build(&[("root-a", "existing")]);
    let green = project.green();
    done(&call(&accept_args(&project, &green, "none")));
    project.set_hash("Requirement", "R-1", "h2:req-1b");
    let green = project.green();
    let message = refusal_of(&call(&accept_args(&project, &green, "none")));
    assert!(message.contains("(--approval)"), "{message}");
    done(&call(&with(
        &accept_args(&project, &green, "none"),
        &["--approval", "ref-a"],
    )));
    assert_eq!(events(&project)[1]["approval"], json!("ref-a"));
}

#[test]
fn r126_r148_the_options_of_a_command_are_refused_when_repeated_valueless_unknown_or_missing() {
    let mut project = Project::build(&[("root-a", "existing")]);
    let green = project.green();
    let mut fixed = accept_args(&project, &green, "none");
    fixed.truncate(fixed.len() - 2);
    for (extra, fragment) in [
        (
            vec!["--by", NAME, "--by", NAME],
            "the option `--by` is given twice",
        ),
        (vec!["--by"], "the option `--by` needs a value"),
        (vec!["--by", NAME, "--bogus"], "unknown option `--bogus`"),
        (vec!["--role", NAME], "unknown option `--role`"),
        (vec!["--by", NAME, "--card", "a"], "unknown option `--card`"),
        (
            vec!["--by", NAME, "--worktrees", "a"],
            "unknown option `--worktrees`",
        ),
        (vec![], "accept: --by is needed"),
    ] {
        let message = refusal_of(&call(&with(&fixed, &extra)));
        assert!(message.contains(fragment), "{extra:?}: {message}");
    }
    assert_eq!(project.bind_file("lock"), "", "nothing was written");
    let harness = accept_harness_args(&project, &green);
    let message = refusal_of(&call(&harness));
    assert!(message.contains("accept-harness: --by is needed"), "{message}");
    let message = refusal_of(&call(&with(&harness, &["--by", NAME, "--strict"])));
    assert!(message.contains("unknown option `--strict`"), "{message}");
    let message = refusal_of(&call(&verify_args(&project, &["--brief-lock", "a"])));
    assert!(message.contains("unknown option `--brief-lock`"), "{message}");
}

#[test]
fn r148_run_refuses_an_unknown_option_or_a_stray_word_before_the_dashes_and_does_nothing() {
    let project = Project::build(&[("root-a", "existing")]);
    let old = project
        .scratch
        .write("cfg/target/nextest/scenarios/junit.xml", "kept");
    let marker = path(&project, "command-was-run");
    let fixed = [
        "run".to_string(),
        project.config().display().to_string(),
        "root-a".to_string(),
        project.spec_json().display().to_string(),
    ];
    let records = path(&project, "new-records");
    let logs = path(&project, "logs");
    for (middle, fragment) in [
        (vec![records.as_str(), "--bogus"], "unknown option `--bogus`"),
        (
            vec![records.as_str(), "stray-word"],
            "unknown option `stray-word`",
        ),
        // the old form of the command: a log folder before the record folder
        (vec![logs.as_str(), records.as_str()], "unknown option `"),
    ] {
        let mut arguments = with(&fixed, &middle);
        arguments.extend(["--", "/usr/bin/touch", marker.as_str()].map(String::from));
        let message = refusal_of(&call(&arguments));
        assert!(message.contains(fragment), "{middle:?}: {message}");
    }
    assert!(!project.path("command-was-run").exists(), "nothing was run");
    assert!(!project.path("new-records").exists(), "nothing was written");
    assert!(!project.path("logs").exists(), "nothing was written");
    assert_eq!(std::fs::read_to_string(old).expect("the old result"), "kept");
}

#[test]
fn r126_r142_an_accept_into_a_lock_folder_that_is_not_there_is_refused_and_writes_nothing() {
    let mut project = Project::build(&[("root-a", "existing")]);
    let green = project.green();
    let mut arguments = accept_args(&project, &green, "none");
    arguments[5] = path(&project, "no-such-folder");
    let message = refusal_of(&call(&arguments));
    assert!(message.contains("is not there"), "{message}");
    assert!(
        !project.path("no-such-folder").exists(),
        "the folder is not made for the accept"
    );
}

#[test]
fn r29_r30_r78_r137_r144_the_verify_command_exits_0_1_or_2_and_writes_the_verdict_file() {
    let mut project = Project::build(&[("root-a", "existing")]);
    let relaxed = call(&verify_args(&project, &[]));
    assert_eq!(
        relaxed.status.code(),
        Some(0),
        "a hole is exit 0 in the non-strict mode: {}",
        text(&relaxed.stderr)
    );
    assert!(
        text(&relaxed.stdout).contains("mode: non-strict"),
        "{}",
        text(&relaxed.stdout)
    );
    let strict = call(&verify_args(&project, &["--strict"]));
    assert_eq!(
        strict.status.code(),
        Some(1),
        "a hole is exit 1 in the strict mode"
    );
    assert!(text(&strict.stdout).contains("mode: strict"));
    let verdict = std::fs::read_to_string(project.path("verdict.txt")).expect("the verdict file");
    assert!(verdict.contains("\"kind\":\"counts\""), "{verdict}");
    assert!(
        !verdict.contains(&project.scratch.path().display().to_string()),
        "no path in the verdict file"
    );
    let green = project.green();
    done(&call(&accept_args(&project, &green, "none")));
    let bound = call(&verify_args(&project, &["--strict"]));
    assert_eq!(bound.status.code(), Some(0), "{}", text(&bound.stdout));
    project.write_in_root("tests/scenarios/s_9.rs", "//! veral: spec-a:S-9\n");
    let orphan = call(&verify_args(&project, &[]));
    assert_eq!(orphan.status.code(), Some(1), "an orphan is exit 1 in both modes");
    std::fs::write(project.spec_json(), "not json").expect("a spec that cannot be read");
    let refused = call(&verify_args(&project, &[]));
    assert_eq!(refused.status.code(), Some(2), "a refusal is exit 2");
    assert!(text(&refused.stdout).is_empty(), "no verdict on a refusal");
    assert!(
        !project.path("verdict.txt").exists(),
        "R-30, R-78: no verdict line of an invalid run is trusted, so the verdict file of an earlier run is removed"
    );
}

#[test]
fn the_commands_gate_start_red_make_and_red_remove_are_not_commands() {
    let scratch = Scratch::new();
    let kept = scratch.write("worktrees-a/scratch-a/file.txt", "Placeholder line A\n");
    let worktrees = scratch.path().join("worktrees-a");
    let (worktrees, repo) = (
        worktrees.to_str().expect("path"),
        scratch.path().to_str().expect("path"),
    );
    for arguments in [
        vec!["gate-start", worktrees],
        vec!["red", "make", repo, "HEAD", worktrees, "scratch-b"],
        vec!["red", "remove", repo, worktrees, "scratch-a"],
    ] {
        let message = refusal_of(&run(&arguments));
        assert!(message.contains("usage:"), "{arguments:?}: {message}");
    }
    assert!(kept.exists());
}

#[test]
fn r125_the_red_check_command_exits_0_for_a_true_red_and_2_for_a_kind_other() {
    let mut project = Project::build(&[("root-a", "new")]);
    let red_cases = project.s1_fail();
    let (red, result) = project.run_cases(&red_cases);
    result.expect("a red run");
    let green = project.green();
    let (config, spec, folder) = (
        path(&project, "cfg/veral.config.veral"),
        path(&project, "spec.json"),
        path(&project, "records"),
    );
    let check = |red: &str| {
        run(&[
            "red",
            "check",
            &config,
            "root-a",
            &spec,
            "S-1",
            &format!("{folder}/run.root-a.{red}.json"),
            &format!("{folder}/run.root-a.{green}.json"),
        ])
    };
    done(&check(&red));
    let other_cases = vec![
        common::project::fail_other("root-a", "s_1::then_1"),
        common::project::fail_other("root-a", "s_1::then_2"),
    ];
    let (other, result) = project.run_cases(&other_cases);
    result.expect("a run");
    let bad = check(&other);
    assert_eq!(bad.status.code(), Some(2));
    assert!(
        text(&bad.stderr).contains("assert without a message"),
        "{}",
        text(&bad.stderr)
    );
}

/// A project with a red run, its commit `commit-a` and a green run, a temporary folder of its own and the arguments of a `tdd`
/// accept.
struct Tdd {
    project: Project,
    red: String,
    green: String,
    temporary: PathBuf,
}

impl Tdd {
    fn new() -> Self {
        let mut project = Project::new();
        let red_cases = project.s1_fail();
        let (red, result) = project.run_cases(&red_cases);
        result.expect("a valid red run");
        project.commit_red();
        project.write_in_root("src/lib.rs", "// Placeholder line G\n");
        let (green, result) = project.run_cases(&[pass("s_1::then_1"), pass("s_1::then_2")]);
        result.expect("a valid green run");
        let temporary = project.path("temporary");
        std::fs::create_dir_all(&temporary).expect("a temporary folder");
        Self {
            project,
            red,
            green,
            temporary,
        }
    }

    fn arguments(&self) -> Vec<String> {
        with(
            &accept_args(&self.project, &self.green, "tdd"),
            &[
                "--red",
                &self.project.record(&self.red).display().to_string(),
                "--red-commit",
                "commit-a",
                "--repo",
                &path(&self.project, "cfg"),
            ],
        )
    }

    fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_veral"));
        command.args(self.arguments()).env("TMPDIR", &self.temporary);
        command
    }

    fn left(&self) -> Vec<String> {
        names(&self.temporary)
    }

    fn worktrees_of_the_repository(&self) -> usize {
        let output = Command::new("/usr/bin/git")
            .arg("-C")
            .arg(self.project.path("cfg"))
            .args(["worktree", "list"])
            .output()
            .expect("git runs");
        text(&output.stdout).lines().count()
    }
}

fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .expect("the folder is listed")
        .map(|entry| entry.expect("an entry").file_name().to_string_lossy().to_string())
        .collect();
    names.sort();
    names
}

fn executable(scratch: &Scratch, relative: &str, script: &str) {
    let file = scratch.write(relative, script);
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).expect("executable");
}

#[test]
fn r124_r153_a_tdd_accept_makes_its_own_temporary_worktree_and_leaves_none() {
    let tdd = Tdd::new();
    done(&tdd.command().output().expect("the program runs"));
    assert_eq!(
        tdd.left(),
        Vec::<String>::new(),
        "the temporary folder is empty again"
    );
    assert_eq!(tdd.worktrees_of_the_repository(), 1, "git keeps no record of it");
    assert_eq!(events(&tdd.project)[0]["run_ids"], json!([tdd.red, tdd.green]));
}

#[test]
fn r124_r153_a_tdd_accept_that_is_refused_at_the_worktree_leaves_no_folder_and_no_worktree() {
    let tdd = Tdd::new();
    // git cannot keep its record of a worktree, so it cannot make one
    std::fs::write(tdd.project.path("cfg/.git/worktrees"), "Placeholder line A\n").expect("a file");
    let message = refusal_of(&tdd.command().output().expect("the program runs"));
    assert!(message.contains("could not make the worktree"), "{message}");
    assert_eq!(tdd.left(), Vec::<String>::new());
    std::fs::remove_file(tdd.project.path("cfg/.git/worktrees")).expect("removed");
    // a red record of another tree than the red commit
    let record = std::fs::read_to_string(tdd.project.record(&tdd.red)).expect("the red record");
    let mut value: Value = serde_json::from_str(&record).expect("a record");
    value["tree_fingerprint"] = json!("h2:another-tree");
    std::fs::write(tdd.project.record(&tdd.red), value.to_string()).expect("written");
    let message = refusal_of(&tdd.command().output().expect("the program runs"));
    assert!(message.contains("is not the tree fingerprint"), "{message}");
    assert_eq!(tdd.left(), Vec::<String>::new());
    assert_eq!(tdd.worktrees_of_the_repository(), 1);
}

#[test]
fn r153_a_tdd_accept_leaves_the_record_of_another_worktree_whose_folder_is_away() {
    let tdd = Tdd::new();
    let second = tdd.project.path("second-worktree");
    let added = Command::new("/usr/bin/git")
        .arg("-C")
        .arg(tdd.project.path("cfg"))
        .args(["worktree", "add", "--detach"])
        .arg(&second)
        .arg("commit-a")
        .output()
        .expect("git runs");
    assert!(added.status.success(), "{}", text(&added.stderr));
    std::fs::rename(&second, tdd.project.path("moved-away")).expect("the folder is moved away");
    done(&tdd.command().output().expect("the program runs"));
    assert_eq!(
        tdd.worktrees_of_the_repository(),
        2,
        "git still knows the worktree whose folder is away"
    );
}

#[test]
fn r153_a_folder_that_the_accept_did_not_make_is_never_removed_even_at_the_name_it_would_use() {
    let tdd = Tdd::new();
    std::fs::create_dir_all(tdd.temporary.join("veral-red-other")).expect("another folder");
    // `exec` keeps the process id, so the script can plant a folder at the name that the accept makes
    let plant = r#"mkdir "$TMPDIR/veral-red-$$-0" && echo keep > "$TMPDIR/veral-red-$$-0/keep.txt" && exec "$0" "$@""#;
    let child = Command::new("/bin/sh")
        .args(["-c", plant, env!("CARGO_BIN_EXE_veral")])
        .args(tdd.arguments())
        .env("TMPDIR", &tdd.temporary)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("the program runs");
    let planted = tdd.temporary.join(format!("veral-red-{}-0", child.id()));
    let output = child.wait_with_output().expect("the program ends");
    let message = refusal_of(&output);
    assert!(
        message.contains(&planted.display().to_string()),
        "the refusal names the folder: {message}"
    );
    assert_eq!(
        std::fs::read_to_string(planted.join("keep.txt")).expect("the planted file is kept"),
        "keep\n"
    );
    assert!(tdd.temporary.join("veral-red-other").is_dir());
    assert_eq!(tdd.project.bind_file("lock"), "", "nothing was written");
}

#[test]
fn r148_a_relative_entry_of_the_path_is_never_used_to_find_git() {
    let tdd = Tdd::new();
    let marker = tdd.project.path("fake-git-was-run");
    executable(
        &tdd.project.scratch,
        "relative-bin/git",
        &format!("#!/bin/sh\ntouch '{}'\nexit 1\n", marker.display()),
    );
    let output = tdd
        .command()
        .current_dir(tdd.project.scratch.path())
        .env("PATH", "relative-bin:/usr/bin:/bin")
        .output()
        .expect("the program runs");
    assert!(!marker.exists(), "a git in a relative PATH entry was run");
    done(&output);
}

#[test]
fn r148_a_tdd_accept_with_no_git_on_the_path_is_refused() {
    let tdd = Tdd::new();
    let output = tdd
        .command()
        .env("PATH", &tdd.temporary)
        .output()
        .expect("the program runs");
    let message = refusal_of(&output);
    assert!(message.contains("no git was found"), "{message}");
    assert_eq!(tdd.project.bind_file("lock"), "", "nothing was written");
    assert_eq!(tdd.left(), Vec::<String>::new());
}

#[test]
fn r148_the_hooks_of_the_repository_do_not_run_when_the_temporary_worktree_is_made() {
    let tdd = Tdd::new();
    let marker = tdd.project.path("hook-was-run");
    executable(
        &tdd.project.scratch,
        "cfg/.git/hooks/post-checkout",
        &format!("#!/bin/sh\ntouch '{}'\n", marker.display()),
    );
    done(&tdd.command().output().expect("the program runs"));
    assert!(!marker.exists(), "a hook of the repository ran");
}
