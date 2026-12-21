//! Red kinds (Term `red-kind`): one for a scenario, counted under the name `red` (R-36, R-79); the name `evidence_kind` is kept for
//! the five evidence kinds (R-121). Only an assertion is a red test (R-64).

use crate::closed::{FailureKind, RedKind, TestResult};
use crate::record::TestOutcome;
use crate::refusal::Refusal;
use std::collections::BTreeMap;

/// The one red kind that an accept names for a scenario: exactly one name, a known kind, and not `mutant` (not built before slice 5).
pub fn single(names: &[&str]) -> Result<RedKind, Refusal> {
    let [name] = names else {
        return Err(Refusal::new(format!(
            "a scenario has exactly one red kind, and {} were named",
            names.len()
        )));
    };
    match RedKind::parse(name) {
        RedKind::Unknown(unknown) => Err(Refusal::new(format!("the red kind `{unknown}` is not known"))),
        RedKind::Mutant => Err(Refusal::new("the red kind `mutant` is not built before slice 5")),
        known => Ok(known),
    }
}

/// The text printed on a requirement's verdict line for the red kinds of its scenarios: `tdd`, `demo` and `none` always, then
/// `mutant` when there is one, then any other kind by name.
#[must_use]
pub fn red_line(kinds: &[RedKind]) -> String {
    let count = |wanted: &RedKind| kinds.iter().filter(|kind| *kind == wanted).count();
    let mut parts: Vec<String> = [RedKind::Tdd, RedKind::Demo, RedKind::None]
        .iter()
        .map(|kind| format!("{} {}", kind.as_str(), count(kind)))
        .collect();
    if count(&RedKind::Mutant) > 0 {
        parts.push(format!("mutant {}", count(&RedKind::Mutant)));
    }
    let mut others: BTreeMap<&str, usize> = BTreeMap::new();
    for kind in kinds {
        if let RedKind::Unknown(name) = kind {
            *others.entry(name.as_str()).or_default() += 1;
        }
    }
    parts.extend(
        others
            .into_iter()
            .map(|(name, number)| format!("{name} {number}")),
    );
    format!("red: {}", parts.join(", "))
}

/// Whether a test counts as red: it failed, and its failure kind is `assert`.
#[must_use]
pub fn is_red(test: &TestOutcome) -> bool {
    test.result == TestResult::Fail && test.failure_kind == Some(FailureKind::Assert)
}
