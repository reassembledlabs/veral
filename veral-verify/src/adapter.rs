//! The adapter layer (Term `adapter`): the part of the binder that knows one language: its scenario files, its result files and
//! its failure kinds. Stage C builds the Rust adapter only; a root that names another language is a fault of the config (R-72).

use crate::record::TestOutcome;
use crate::refusal::Refusal;
use crate::rust_adapter::RustAdapter;

/// What a stub copies from a scenario (the `stubs` field of a `Spec`): `lines` copies the given, when and then lines, `ids` copies
/// only ids (R-87).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StubText {
    /// The lines of the scenario are copied into the stub as comments.
    Lines,
    /// Only ids are copied.
    Ids,
}

impl StubText {
    /// The value of the config text `lines` or `ids`; any other text is a refusal.
    pub fn parse(text: &str) -> Result<Self, Refusal> {
        match text {
            "lines" => Ok(Self::Lines),
            "ids" => Ok(Self::Ids),
            other => Err(Refusal::new(format!(
                "config: the stubs setting must be `lines` or `ids`, not `{other}`"
            ))),
        }
    }
}

/// A scenario of `spec.json` as the stub writer reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScenarioText {
    /// The scenario id.
    pub id: String,
    /// The requirement ids it verifies.
    pub verifies: Vec<String>,
    /// The `given` lines.
    pub given: Vec<String>,
    /// The `when` lines.
    pub when: Vec<String>,
    /// The `then` lines.
    pub then: Vec<String>,
}

/// One language of a root.
pub trait Adapter: Sync {
    /// The scenario token of a scenario id: the part of file and test names that stands for it.
    fn token(&self, scenario_id: &str) -> Result<String, Refusal>;
    /// The file name of a scenario file for a token.
    fn file_name(&self, token: &str) -> String;
    /// The header line of a scenario file (the first line, which names the spec and the scenario).
    fn header_line(&self, spec: &str, scenario_id: &str) -> String;
    /// The spec id and the scenario id that a header line names, if the line is a header line.
    fn parse_header(&self, first_line: &str) -> Option<(String, String)>;
    /// The token of a scenario file name, if the name is the name of a scenario file (the harness file is none).
    fn scenario_file_token(&self, file_name: &str) -> Option<String>;
    /// The text of a stub file.
    fn stub(&self, spec: &str, scenario: &ScenarioText, text: StubText) -> Result<String, Refusal>;
    /// Whether the text of a scenario file still holds the stub marker line (R-82).
    fn holds_stub_marker(&self, file_text: &str) -> bool;
    /// The name of the file in the scenario folder that includes the scenario files.
    fn harness_file(&self) -> &'static str;
    /// The line of the harness file that includes the scenario file of a token (R-88).
    fn harness_line(&self, token: &str) -> String;
    /// The scenario token that a reported test id carries as its module segment, if it has one.
    fn token_of_test(&self, test_id: &str) -> Option<String>;
    /// The name of the test binary of the scenario files, which a claimed test must be reported from (R-7). `scenarios` is the
    /// scenario folder of the root as the config writes it.
    fn scenario_binary(&self, scenarios: &str) -> String;
    /// Whether a reported test id is of the test binary of that name.
    fn is_in_binary(&self, test_id: &str, binary: &str) -> bool;
    /// The native result bytes as neutral outcomes with a failure kind for each failure. `scenarios` is the scenario folder of
    /// the root as the config writes it.
    fn parse_results(&self, bytes: &[u8], scenarios: &str) -> Result<Vec<TestOutcome>, Refusal>;
}

static RUST: RustAdapter = RustAdapter;

/// The adapter of a language, or a fault of the config (R-72).
pub fn adapter_for(language: &str) -> Result<&'static dyn Adapter, Refusal> {
    match language {
        "rust" => Ok(&RUST),
        other => Err(Refusal::new(format!(
            "config: there is no adapter for the language `{other}`; only `rust` is built"
        ))),
    }
}
