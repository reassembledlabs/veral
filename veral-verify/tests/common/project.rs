//! A whole project for the tests of stage D: a config of one or two Rust roots, a `spec.json` with Terms, requirements and
//! scenarios, scenario files, a record folder and a lock folder. `run` is called with a small shell command that copies a `JUnit`
//! fixture into the result path, so no test starts cargo. Placeholder words only.
#![allow(dead_code)]
#![cfg(unix)]

use super::Scratch;
use serde_json::{Value, json};
use std::fmt::Write as _;
use std::path::PathBuf;
use veral_verify::accept::{AcceptRequest, Accepted, accept};
use veral_verify::refusal::Refusal;
use veral_verify::run::{RunRequest, RunSummary, run};
use veral_verify::verify::{Verdict, VerifyRequest, verify};

/// Who accepts in the fixtures.
pub const BY: &str = "person-a";
/// The binary id that nextest reports for the scenario test binary of the fixtures.
pub const BIN: &str = "crate-a::scenarios";

/// A passing testcase.
pub fn pass(name: &str) -> String {
    format!(r#"<testcase name="{name}" classname="{BIN}"/>"#)
}

/// A testcase that failed by `assert!` in its own scenario file, as nextest writes it (FORMATS section 8).
pub fn fail_assert(root: &str, name: &str) -> String {
    let token = name.split("::").next().unwrap_or(name);
    format!(
        "<testcase name=\"{name}\" classname=\"{BIN}\"><failure message=\"m\" type=\"test failure with exit code 101\">thread '{name}' (1) panicked at {root}/tests/scenarios/{token}.rs:5:5:\nassertion failed: false\nnote: run with `RUST_BACKTRACE=1` environment variable to display a backtrace</failure></testcase>"
    )
}

/// A testcase that failed by a stub panic (kind `other`).
pub fn fail_other(root: &str, name: &str) -> String {
    let token = name.split("::").next().unwrap_or(name);
    format!(
        "<testcase name=\"{name}\" classname=\"{BIN}\"><failure message=\"m\" type=\"t\">thread '{name}' (1) panicked at {root}/tests/scenarios/{token}.rs:5:5:\nstub: not written\nnote: run with `RUST_BACKTRACE=1`</failure></testcase>"
    )
}

/// A skipped testcase.
pub fn skip(name: &str) -> String {
    format!(r#"<testcase name="{name}" classname="{BIN}"><skipped/></testcase>"#)
}

/// A testcase in another test binary.
pub fn pass_in(binary: &str, name: &str) -> String {
    format!(r#"<testcase name="{name}" classname="{binary}"/>"#)
}

/// One root of the project: its id and its origin.
struct Root {
    id: String,
    origin: String,
}

/// The project: files below one scratch folder.
pub struct Project {
    pub scratch: Scratch,
    roots: Vec<Root>,
    current: usize,
    spec: Value,
    runs: usize,
}

/// What an accept is asked for; the defaults accept `S-1` of the current root with the red kind `none`.
pub struct Opts<'a> {
    pub scenario: &'a str,
    pub kind: &'a str,
    pub green: &'a str,
    pub red: Option<&'a str>,
    pub approval: Option<&'a str>,
}

impl<'a> Opts<'a> {
    pub fn new(green: &'a str) -> Self {
        Self {
            scenario: "S-1",
            kind: "none",
            green,
            red: None,
            approval: None,
        }
    }
}

fn base_spec() -> Value {
    let term =
        |id: &str| json!({"class": "Term", "id": id, "hash": format!("h2:{id}"), "fields": [["word", id]]});
    json!({
        "format": "veral-spec/1", "hash_scheme": "h2", "spec": "spec-a",
        "produced_by": {"tool": "veral", "version": "0.2.0"}, "schema_hash": "h2:0", "digest": "h2:1",
        "items": [
            term("t-a"), term("t-b"),
            {"class": "Requirement", "id": "R-1", "hash": "h2:req-1", "fields": [
                ["system", "t-a"], ["uses", "t-b"], ["response", "Placeholder line A"], ["status", "approved"]]},
            {"class": "Scenario", "id": "S-1", "hash": "h2:scen-1", "fields": [
                ["verifies", "R-1"], ["when", "Placeholder line B"],
                ["then", "Placeholder line C"], ["then", "Placeholder line D"]]},
        ],
        "links": [], "checked": [], "not_checked": [], "map": {"sources": [], "at": []}
    })
}

impl Project {
    /// One root `root-a`, origin `new`, with the scenario `S-1` (two `then` lines) and its scenario file.
    pub fn new() -> Self {
        Self::build(&[("root-a", "new")])
    }

    pub fn build(roots: &[(&str, &str)]) -> Self {
        Self::build_with(roots, "ids")
    }

    /// Like `build`, with the `stubs` setting of the spec (`ids` or `lines`).
    pub fn build_with(roots: &[(&str, &str)], stubs: &str) -> Self {
        let scratch = Scratch::new();
        let mut config = format!(
            "Spec spec-a\n    schema     schema.veral\n    files      spec.veral\n    stubs      {stubs}\n\n"
        );
        for (id, origin) in roots {
            write!(
                config,
                "Root {id}\n    spec       spec-a\n    language   rust\n    origin     {origin}\n    scenarios  {id}/tests/scenarios\n    tree       {id}\n    ignore     {id}/target\n    harness    {id}/tests/scenarios\n    harness    {id}/Cargo.toml\n    results    {id}/target/out/junit.xml\n\n"
            )
            .expect("a String takes a write");
        }
        scratch.write("cfg/veral.config.veral", &config);
        std::fs::create_dir_all(scratch.path().join("locks")).expect("locks");
        let project = Self {
            scratch,
            roots: roots
                .iter()
                .map(|(id, origin)| Root {
                    id: (*id).to_string(),
                    origin: (*origin).to_string(),
                })
                .collect(),
            current: 0,
            spec: base_spec(),
            runs: 0,
        };
        project.write_spec();
        for root in &project.roots {
            let id = root.id.clone();
            project
                .scratch
                .write(&format!("cfg/{id}/src/lib.rs"), "// Placeholder line E\n");
            project
                .scratch
                .write(&format!("cfg/{id}/Cargo.toml"), "# Placeholder line F\n");
            project
                .scratch
                .write(&format!("cfg/{id}/tests/scenarios/main.rs"), "mod s_1;\n");
            project.scratch.write(
                &format!("cfg/{id}/tests/scenarios/s_1.rs"),
                &Self::scenario_text("S-1"),
            );
        }
        project
    }

    /// The text of a scenario file with two tests and no stub marker.
    pub fn scenario_text(id: &str) -> String {
        format!(
            "//! veral: spec-a:{id}\n//! verifies R-1\n\n#[test]\nfn then_1() {{\n    assert_eq!(1, 1);\n}}\n\n#[test]\nfn then_2() {{\n    assert_eq!(2, 2);\n}}\n"
        )
    }

    /// Makes the root of that id the one the methods work on.
    pub fn at(&mut self, root: &str) -> &mut Self {
        self.current = self
            .roots
            .iter()
            .position(|each| each.id == root)
            .expect("a root of the project");
        self
    }

    pub fn root(&self) -> &str {
        &self.roots[self.current].id
    }

    pub fn origin(&self) -> &str {
        &self.roots[self.current].origin
    }

    pub fn path(&self, relative: &str) -> PathBuf {
        self.scratch.path().join(relative)
    }

    pub fn config(&self) -> PathBuf {
        self.path("cfg/veral.config.veral")
    }

    pub fn spec_json(&self) -> PathBuf {
        self.path("spec.json")
    }

    pub fn write_spec(&self) {
        self.scratch.write("spec.json", &self.spec.to_string());
    }

    /// The item of a class and an id, to change and then `write_spec`.
    pub fn item(&mut self, class: &str, id: &str) -> &mut Value {
        self.spec["items"]
            .as_array_mut()
            .expect("items")
            .iter_mut()
            .find(|item| item["class"] == class && item["id"] == id)
            .expect("an item of the spec")
    }

    /// A `Term` item of that id.
    pub fn spec_term(&mut self, id: &str) {
        let term = json!({"class": "Term", "id": id, "hash": format!("h2:{id}"), "fields": [["word", id]]});
        self.spec["items"].as_array_mut().expect("items").push(term);
        self.write_spec();
    }

    pub fn set_hash(&mut self, class: &str, id: &str, hash: &str) {
        self.item(class, id)["hash"] = json!(hash);
        self.write_spec();
    }

    pub fn add_field(&mut self, class: &str, id: &str, name: &str, value: &str) {
        self.item(class, id)["fields"]
            .as_array_mut()
            .expect("fields")
            .push(json!([name, value]));
        self.write_spec();
    }

    pub fn set_status(&mut self, id: &str, status: &str) {
        for pair in self.item("Requirement", id)["fields"]
            .as_array_mut()
            .expect("fields")
        {
            if pair[0] == "status" {
                pair[1] = json!(status);
            }
        }
        self.write_spec();
    }

    /// A scenario `id` that verifies `R-1` with `thens` `then` lines, a scenario file with two tests and its harness line.
    pub fn add_scenario(&mut self, id: &str, thens: usize) {
        let mut fields = vec![json!(["verifies", "R-1"]), json!(["when", "Placeholder line B"])];
        fields.extend((0..thens).map(|number| json!(["then", format!("Placeholder line T{number}")])));
        let hash = format!("h2:scen-{}", id.to_lowercase());
        self.spec["items"]
            .as_array_mut()
            .expect("items")
            .push(json!({"class": "Scenario", "id": id, "hash": hash, "fields": fields}));
        self.write_spec();
        self.add_scenario_files(id);
    }

    /// The scenario file of `id` and its harness line in the current root (the spec already holds the scenario).
    pub fn add_scenario_files(&self, id: &str) {
        let token = id.to_lowercase().replace('-', "_");
        let root = self.root().to_string();
        self.scratch.write(
            &format!("cfg/{root}/tests/scenarios/{token}.rs"),
            &Self::scenario_text(id),
        );
        let main =
            std::fs::read_to_string(self.path(&format!("cfg/{root}/tests/scenarios/main.rs"))).expect("main");
        self.scratch.write(
            &format!("cfg/{root}/tests/scenarios/main.rs"),
            &format!("{main}mod {token};\n"),
        );
    }

    /// An item of a class and an id taken out of the spec.
    pub fn remove_item(&mut self, class: &str, id: &str) {
        self.spec["items"]
            .as_array_mut()
            .expect("items")
            .retain(|item| !(item["class"] == class && item["id"] == id));
        self.write_spec();
    }

    /// An item of any class added to the spec.
    pub fn add_item(&mut self, item: Value) {
        self.spec["items"].as_array_mut().expect("items").push(item);
        self.write_spec();
    }

    /// Moves the tree of the current root (a source file that is no harness), so that the records of the runs before are of another tree.
    pub fn touch_src(&self, text: &str) {
        self.write_in_root("src/lib.rs", &format!("// {text}\n"));
    }

    pub fn write_in_root(&self, relative: &str, text: &str) {
        self.scratch
            .write(&format!("cfg/{}/{relative}", self.root()), text);
    }

    pub fn read_in_root(&self, relative: &str) -> String {
        std::fs::read_to_string(self.path(&format!("cfg/{}/{relative}", self.root())))
            .expect("a file of the root")
    }

    /// The tests of the scenario `S-1` with every test of `names` passing.
    pub fn s1_pass() -> Vec<String> {
        vec![pass("s_1::then_1"), pass("s_1::then_2")]
    }

    pub fn s1_fail(&self) -> Vec<String> {
        vec![
            fail_assert(self.root(), "s_1::then_1"),
            fail_assert(self.root(), "s_1::then_2"),
        ]
    }

    /// A fresh run id.
    pub fn next_run_id(&mut self) -> String {
        self.runs += 1;
        format!("run-{}", self.runs)
    }

    /// Runs a shell script as the test command of a run; `$1` is the fixture file. The script runs in the folder of the config.
    pub fn run_script(&self, run_id: &str, script: &str, cases: &[String]) -> Result<RunSummary, Refusal> {
        self.scratch.write(
            "fixtures/junit.xml",
            &format!(
                "<testsuites><testsuite name=\"{BIN}\">{}</testsuite></testsuites>",
                cases.concat()
            ),
        );
        let fixture = self.path("fixtures/junit.xml").display().to_string();
        let command: Vec<String> = ["/bin/sh", "-c", script, "sh", &fixture]
            .iter()
            .map(ToString::to_string)
            .collect();
        run(&RunRequest {
            run_id: Some(run_id),
            config: &self.config(),
            root: self.root(),
            spec_json: &self.spec_json(),
            record_folder: &self.path("records"),
            command: &command,
        })
    }

    /// The script that copies the fixture into the result path and exits with `code`.
    pub fn copy_script(&self, code: i32) -> String {
        let root = self.root();
        format!("mkdir -p {root}/target/out && cp \"$1\" {root}/target/out/junit.xml; exit {code}")
    }

    /// A run whose command exits 0 when every case passes and 101 when one fails.
    pub fn run_cases(&mut self, cases: &[String]) -> (String, Result<RunSummary, Refusal>) {
        let run_id = self.next_run_id();
        let code = if cases.iter().any(|case| case.contains("<failure")) {
            101
        } else {
            0
        };
        let result = self.run_script(&run_id, &self.copy_script(code), cases);
        (run_id, result)
    }

    /// A passing run of `S-1`; returns its run id.
    pub fn green(&mut self) -> String {
        let (run_id, result) = self.run_cases(&Self::s1_pass());
        result.expect("a valid green run");
        run_id
    }

    /// The record file of a run id on the current root.
    pub fn record(&self, run_id: &str) -> PathBuf {
        self.path(&format!("records/run.{}.{run_id}.json", self.root()))
    }

    /// Commits the folder of the config as it is now in a repository of its own (made at the first call) and tags it `commit-a`,
    /// the red commit that `accept_with` names. The run of the red record is made on the tree that this commit holds.
    pub fn commit_red(&self) {
        let folder = self.path("cfg");
        let git = |arguments: &[&str]| {
            let status = std::process::Command::new("/usr/bin/git")
                .arg("-C")
                .arg(&folder)
                .args([
                    "-c",
                    "user.name=Placeholder",
                    "-c",
                    "user.email=placeholder@example.invalid",
                ])
                .args(arguments)
                .status()
                .expect("git runs");
            assert!(status.success(), "git {arguments:?}");
        };
        if !folder.join(".git").exists() {
            git(&["init", "-q", "-b", "main"]);
        }
        git(&["add", "-A"]);
        git(&["commit", "-q", "--allow-empty", "-m", "Placeholder commit"]);
        git(&["tag", "-f", "commit-a"]);
    }

    /// Accepts as `opts` say; the red commit is `commit-a` (see `commit_red`) in the folder of the config when there is a red record.
    pub fn accept_with(&self, opts: &Opts<'_>) -> Result<Accepted, Refusal> {
        let green = self.record(opts.green);
        let red = opts.red.map(|run_id| self.record(run_id));
        let repo = self.path("cfg");
        accept(&AcceptRequest {
            config: &self.config(),
            root: self.root(),
            spec_json: &self.spec_json(),
            scenario: opts.scenario,
            lock_folder: &self.path("locks"),
            record_folder: &self.path("records"),
            green: &green,
            red: red.as_deref(),
            red_kind: opts.kind,
            red_commit: opts.red.map(|_| "commit-a"),
            repo: opts.red.map(|_| repo.as_path()),
            approval: opts.approval,
            by: BY,
        })
    }

    /// The whole test-first path for `S-1`: a red run, a change to the code, a green run, and `accept` as `tdd`. Returns the green job.
    pub fn accepted_tdd(&mut self) -> String {
        let red_cases = self.s1_fail();
        let (red, result) = self.run_cases(&red_cases);
        result.expect("a valid red run");
        self.commit_red();
        let root = self.root().to_string();
        self.scratch
            .write(&format!("cfg/{root}/src/lib.rs"), "// Placeholder line G\n");
        let green = self.green();
        let mut opts = Opts::new(&green);
        opts.kind = "tdd";
        opts.red = Some(&red);
        self.accept_with(&opts).expect("the accept");
        green
    }

    /// A green run and an accept with red kind `none`.
    pub fn accepted_none(&mut self) -> String {
        let green = self.green();
        self.accept_with(&Opts::new(&green)).expect("the accept");
        green
    }

    /// The tree fingerprint of the current root now.
    pub fn fingerprint(&self) -> String {
        let config = veral_verify::config::Config::read_file(&self.config()).expect("config");
        let records = self.path("records");
        veral_verify::fingerprint::checked_fingerprint(
            &self.path("cfg"),
            config.root(self.root()).expect("root"),
            veral_verify::fingerprint::Outside {
                record_folder: &records,
            },
        )
        .expect("fingerprint")
        .value
    }

    /// The text of a file of the lock folder of the current root: `lock` or `events`.
    pub fn bind_file(&self, extension: &str) -> String {
        std::fs::read_to_string(self.path(&format!("locks/veral.{}.{extension}", self.root())))
            .unwrap_or_default()
    }

    pub fn write_bind_file(&self, extension: &str, text: &str) {
        self.scratch
            .write(&format!("locks/veral.{}.{extension}", self.root()), text);
    }

    /// Writes a run record by hand (no `run` was made).
    pub fn forge_record(&self, run_id: &str, fingerprint: &str, exit_code: i64, tests: &[(&str, &str)]) {
        let tests: Vec<Value> = tests
            .iter()
            .map(|(id, outcome)| json!({"test_id": id, "outcome": outcome}))
            .collect();
        let record = json!({"run_id": run_id, "tree_fingerprint": fingerprint, "exit_code": exit_code, "tests": tests});
        self.scratch.write(
            &format!("records/run.{}.{run_id}.json", self.root()),
            &format!("{}\n", veral_verify::json::canonical(&record)),
        );
    }

    pub fn verify(&self, strict: bool) -> Result<Verdict, Refusal> {
        verify(&VerifyRequest {
            config: &self.config(),
            spec_json: &self.spec_json(),
            record_folder: &self.path("records"),
            lock_folder: &self.path("locks"),
            strict,
        })
    }

    /// The first printed line about a pair of scenario and root, such as `S-1 root-a: bound`.
    pub fn pair_line(verdict: &Verdict, scenario: &str, root: &str) -> String {
        let start = format!("{scenario} {root}: ");
        verdict
            .print
            .lines()
            .find(|line| line.starts_with(&start))
            .unwrap_or_else(|| panic!("no line for {scenario} in {root}:\n{}", verdict.print))
            .to_string()
    }
}
