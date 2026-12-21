//! The Rust adapter: scenario files as modules of one test binary, results from cargo-nextest's `JUnit` file (`FORMATS.md`, section
//! 8). A test is `tests/scenarios/<token>.rs` with tests `then_<n>`, included by a line of `tests/scenarios/main.rs`.

use crate::adapter::{Adapter, ScenarioText, StubText};
use crate::closed::{FailureKind, SkipReason, TestResult};
use crate::junit::{self, Element};
use crate::record::TestOutcome;
use crate::refusal::Refusal;
use std::fmt::Write as _;

/// The stub marker line: alone on its line, it makes a scenario file a stub (R-82).
const MARKER: &str = "//! veral-stub: remove this line when the tests are written.";
/// The elements of a retried test: the profile never retries (R-20), so a file that holds one is refused.
const RETRIES: [&str; 4] = ["flakyFailure", "flakyError", "rerunFailure", "rerunError"];

/// The adapter of the language `rust`.
#[derive(Debug, Clone, Copy)]
pub struct RustAdapter;

/// A text that is copied into a comment line must not break the line.
fn comment_safe(text: &str, what: &str) -> Result<(), Refusal> {
    if text.chars().any(|each| each.is_control() && each != '\t') {
        return Err(Refusal::new(format!(
            "stubs: the {what} holds a line break or a control character, which a stub cannot copy"
        )));
    }
    Ok(())
}

impl Adapter for RustAdapter {
    fn token(&self, scenario_id: &str) -> Result<String, Refusal> {
        let starts_well = scenario_id
            .chars()
            .next()
            .is_some_and(|first| first.is_ascii_alphabetic());
        let all_plain = scenario_id
            .chars()
            .all(|each| each.is_ascii_alphanumeric() || each == '-' || each == '_');
        if !starts_well || !all_plain {
            return Err(Refusal::new(format!(
                "stubs: the scenario id `{scenario_id}` does not make a file name (letters, digits, - and _, starting with a letter)"
            )));
        }
        Ok(scenario_id.to_ascii_lowercase().replace('-', "_"))
    }

    fn file_name(&self, token: &str) -> String {
        format!("{token}.rs")
    }

    fn header_line(&self, spec: &str, scenario_id: &str) -> String {
        format!("//! veral: {spec}:{scenario_id}")
    }

    fn stub(&self, spec: &str, scenario: &ScenarioText, text: StubText) -> Result<String, Refusal> {
        self.token(&scenario.id)?;
        comment_safe(spec, "spec id")?;
        if scenario.then.is_empty() {
            return Err(Refusal::new(format!(
                "stubs: the scenario {} has no `then` line, so its stub would hold no test",
                scenario.id
            )));
        }
        let mut out = format!("{}\n{MARKER}\n", self.header_line(spec, &scenario.id));
        for requirement in &scenario.verifies {
            comment_safe(requirement, "verifies line")?;
            let _ = writeln!(out, "//! verifies {requirement}");
        }
        if text == StubText::Lines {
            let lines = [
                ("given", &scenario.given),
                ("when ", &scenario.when),
                ("then ", &scenario.then),
            ];
            for (word, list) in lines {
                for line in list {
                    comment_safe(line, "scenario line")?;
                    let _ = writeln!(out, "//! {word} {line}");
                }
            }
        }
        for number in 1..=scenario.then.len() {
            let _ = write!(
                out,
                "\n#[test]\nfn then_{number}() {{\n    panic!(\"stub: then_{number} of {} is not written\");\n}}\n",
                scenario.id
            );
        }
        Ok(out)
    }

    fn parse_header(&self, first_line: &str) -> Option<(String, String)> {
        let (spec, scenario) = first_line.strip_prefix("//! veral: ")?.split_once(':')?;
        (!spec.is_empty() && !scenario.is_empty()).then(|| (spec.to_string(), scenario.to_string()))
    }

    fn scenario_file_token(&self, file_name: &str) -> Option<String> {
        let token = file_name.strip_suffix(".rs")?;
        (!token.is_empty() && file_name != self.harness_file()).then(|| token.to_string())
    }

    fn holds_stub_marker(&self, file_text: &str) -> bool {
        file_text.lines().any(|line| line.trim_end() == MARKER)
    }

    fn harness_file(&self) -> &'static str {
        "main.rs"
    }

    fn harness_line(&self, token: &str) -> String {
        format!("mod {token};")
    }

    fn token_of_test(&self, test_id: &str) -> Option<String> {
        let (_, name) = test_id.split_once(' ')?;
        let (first, _) = name.split_once("::")?;
        (!first.is_empty()).then(|| first.to_string())
    }

    /// The scenario files are modules of the integration test binary that has the name of the scenario folder (`tests/scenarios`
    /// is the binary `scenarios`).
    fn scenario_binary(&self, scenarios: &str) -> String {
        scenarios
            .split('/')
            .rfind(|part| !part.is_empty() && *part != ".")
            .unwrap_or_default()
            .to_string()
    }

    /// The binary id nextest reports is `<crate>::<binary>`: its last segment is the binary.
    fn is_in_binary(&self, test_id: &str, binary: &str) -> bool {
        test_id
            .split_once(' ')
            .and_then(|(id, _)| id.rsplit_once("::"))
            .is_some_and(|(_, last)| last == binary)
    }

    fn parse_results(&self, bytes: &[u8], scenarios: &str) -> Result<Vec<TestOutcome>, Refusal> {
        let text = std::str::from_utf8(bytes)
            .map_err(|_| Refusal::new("result file: it is not valid UTF-8 text"))?;
        let document = junit::parse(text)?;
        let mut cases = Vec::new();
        document.collect("testcase", &mut cases);
        cases.into_iter().map(|case| outcome(case, scenarios)).collect()
    }
}

fn outcome(case: &Element, scenarios: &str) -> Result<TestOutcome, Refusal> {
    let attribute = |name: &str| {
        case.attribute(name)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| Refusal::new(format!("result file: a testcase has no `{name}`")))
    };
    let name = attribute("name")?;
    let test_id = format!("{} {name}", attribute("classname")?);
    if let Some(retry) = case.first_of(&RETRIES) {
        return Err(Refusal::new(format!(
            "result file: the test {test_id} holds a retry (`{retry}`), and a test is never rerun (R-20): run the profile `scenarios`"
        )));
    }
    let mut result = TestOutcome {
        test_id,
        result: TestResult::Pass,
        skip_reason: None,
        failure_kind: None,
    };
    if let Some(failure) = case.first_named(&["failure", "error"]) {
        result.result = TestResult::Fail;
        result.failure_kind = Some(failure_kind(&failure.text, scenarios, name));
    } else if case.first_of(&["skipped"]).is_some() {
        result.result = TestResult::Skip;
        result.skip_reason = Some(SkipReason::Ignored);
    }
    Ok(result)
}

/// `assert` when the first panic in the text of the `failure` element is an assertion (by the two signatures libtest prints) raised
/// in the test's own scenario file; every other failure is `other` (a failure kind of the Term `failure-kind`). The text of
/// `system-err` and `system-out` is never read: it holds the panics a test caught or printed.
fn failure_kind(text: &str, scenarios: &str, test_name: &str) -> FailureKind {
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        if line.starts_with("thread '")
            && let Some((_, location)) = line.split_once(" panicked at ")
        {
            let message: Vec<&str> = lines.by_ref().take(3).collect();
            let asserted = is_assertion(&message) && in_own_file(location, scenarios, test_name);
            return if asserted {
                FailureKind::Assert
            } else {
                FailureKind::Other
            };
        }
    }
    FailureKind::Other
}

/// Whether the lines after a panic header are the message of `assert!(cond)` (`assertion failed: <expression>`) or of
/// `assert_eq!`/`assert_ne!` (`assertion `left == right` failed`, optionally `: <text>`, then the `left` and `right` lines).
/// `assert!(cond, "text")` prints only its text, which `panic!("text")` prints too: it is not told apart.
fn is_assertion(message: &[&str]) -> bool {
    let Some(first) = message.first() else {
        return false;
    };
    if let Some(expression) = first.strip_prefix("assertion failed: ") {
        return !expression.trim().is_empty();
    }
    [
        "assertion `left == right` failed",
        "assertion `left != right` failed",
    ]
    .iter()
    .any(|head| {
        first
            .strip_prefix(head)
            .is_some_and(|tail| tail.is_empty() || tail.starts_with(": "))
    }) && message.get(1).is_some_and(|line| line.starts_with("  left: "))
        && message.get(2).is_some_and(|line| line.starts_with(" right: "))
}

/// Whether the location `path:line:column:` is the file `<token>.rs` directly in the scenario folder, however many folders come
/// before it, for the test whose name starts with the module `<token>`.
fn in_own_file(location: &str, scenarios: &str, test_name: &str) -> bool {
    let Some((token, _)) = test_name.split_once("::") else {
        return false;
    };
    let mut parts = location.trim_end_matches(':').rsplitn(3, ':');
    let (_column, _line, path) = (parts.next(), parts.next(), parts.next());
    let Some((folder, file)) = path
        .map(|each| each.replace('\\', "/"))
        .and_then(|each| each.rsplit_once('/').map(|(a, b)| (a.to_string(), b.to_string())))
    else {
        return false;
    };
    let wanted: Vec<&str> = scenarios
        .split('/')
        .filter(|part| !part.is_empty() && *part != ".")
        .collect();
    let wanted = wanted.join("/");
    let in_folder = folder == wanted || folder.ends_with(&format!("/{wanted}"));
    in_folder && file == format!("{token}.rs")
}
