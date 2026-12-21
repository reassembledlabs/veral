//! `veral lint` (SPEC.md section 13): the shape and the words of each requirement. It checks what a tool can check:
//! the length of the derived sentence, banned words, the obligation and the `source` line, and an adopted outcome that no
//! requirement serves. Active voice, present tense and one thing in each sentence stay a human review.
use crate::data::DataFile;
use crate::report::count;
use crate::schema::Schema;
use crate::show::{has_shape, requirement_sentence, shape, value};
use crate::span::SourceFile;
use std::collections::HashSet;
use std::fmt::Write;

/// The most words a sentence may have.
const MOST_WORDS: usize = 25;

/// The words and phrases a requirement does not use, in the order the findings are given.
const BANNED: [&str; 5] = ["should", "may", "etc.", "properly", "as needed"];

/// The result of a lint: its lines, and how many findings, requirements and adopted outcomes they are about.
pub(crate) struct Linted {
    pub text: String,
    pub findings: usize,
    pub requirements: usize,
    /// The adopted outcomes looked at; 0 when the schema has no outcomes to look at (SPEC.md O30).
    pub outcomes: usize,
}

/// Whether the schema has the class `Outcome` with a field `standing` and the field `serves` on `Requirement`, so that an adopted
/// outcome can be found and told to be served or not.
fn has_outcomes(schema: &Schema) -> bool {
    schema
        .class("Outcome")
        .is_some_and(|class| class.field("standing").is_some())
        && schema
            .class("Requirement")
            .is_some_and(|class| class.field("serves").is_some())
}

/// The ids that some requirement (of any status) names on a `serves` line.
fn served_ids(files: &[DataFile]) -> HashSet<&str> {
    files
        .iter()
        .flat_map(|data| &data.blocks)
        .filter(|block| block.class.text == "Requirement")
        .flat_map(|block| &block.fields)
        .filter(|line| line.name.text == "serves")
        .map(|line| line.value.text.as_str())
        .collect()
}

/// Lints the approved requirements, or all of them. `Err` says what the schema lacks.
pub(crate) fn lint(
    schema: &Schema,
    files: &[DataFile],
    sources: &[SourceFile],
    all: bool,
) -> Result<Linted, String> {
    if !has_shape(schema) {
        return Err(shape("lint"));
    }
    let has_source = schema
        .class("Requirement")
        .is_some_and(|class| class.field("source").is_some());
    let mut text = String::new();
    let (mut findings, mut requirements) = (0, 0);
    for data in files {
        let file = sources.get(data.file).map_or("", |source| source.name.as_str());
        let linted = data
            .blocks
            .iter()
            .filter(|block| block.class.text == "Requirement")
            .filter(|block| all || value(block, "status") == Some("approved"));
        for block in linted {
            requirements += 1;
            let sentence = requirement_sentence(schema, files, block).ok_or_else(|| shape("lint"))?;
            let mut problems = Vec::new();
            let words = sentence.split_whitespace().count();
            if words > MOST_WORDS {
                problems.push(format!(
                    "the sentence has {words} words; the most is {MOST_WORDS}. Shorten it or split it into two requirements."
                ));
            }
            for phrase in BANNED.iter().filter(|phrase| uses(&sentence, phrase)) {
                problems.push(format!(
                    "the sentence uses \"{phrase}\", which is banned. Say it in exact words instead."
                ));
            }
            if let Some(obligation) = value(block, "obligation").filter(|obligation| *obligation != "shall") {
                problems.push(format!(
                    "the obligation is \"{obligation}\", not \"shall\". Change it to shall."
                ));
            }
            if has_source && value(block, "source").is_none() {
                problems.push(
                    "there is no source line. Add one that says where the requirement comes from."
                        .to_string(),
                );
            }
            findings += problems.len();
            for problem in problems {
                let _ = writeln!(text, "{file}:{}: {}: {problem}", block.header.line, block.id.text);
            }
        }
    }
    let mut outcomes = 0;
    if has_outcomes(schema) {
        let served = served_ids(files);
        for data in files {
            let file = sources.get(data.file).map_or("", |source| source.name.as_str());
            let adopted = data
                .blocks
                .iter()
                .filter(|block| block.class.text == "Outcome")
                .filter(|block| value(block, "standing") == Some("adopted"));
            for block in adopted {
                outcomes += 1;
                if !served.contains(block.id.text.as_str()) {
                    findings += 1;
                    let _ = writeln!(
                        text,
                        "{file}:{}: {}: the outcome is adopted, but no requirement serves it. Add a `serves` line for it to a requirement, or change its standing.",
                        block.header.line, block.id.text
                    );
                }
            }
        }
        let _ = writeln!(
            text,
            "{} in {} and {}.",
            count(findings, "finding"),
            count(requirements, "requirement"),
            count(outcomes, "adopted outcome")
        );
    } else {
        let _ = writeln!(
            text,
            "{} in {}.",
            count(findings, "finding"),
            count(requirements, "requirement")
        );
    }
    Ok(Linted {
        text,
        findings,
        requirements,
        outcomes,
    })
}

/// Whether the sentence has the phrase as whole words, ignoring case and the width of the spaces.
fn uses(sentence: &str, phrase: &str) -> bool {
    let text = sentence
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let ends_in_letter = phrase.ends_with(|c: char| c.is_alphanumeric());
    let mut from = 0;
    while let Some(found) = text[from..].find(phrase) {
        let start = from + found;
        let end = start + phrase.len();
        let before = text[..start]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_alphanumeric());
        let after = !ends_in_letter || text[end..].chars().next().is_none_or(|c| !c.is_alphanumeric());
        if before && after {
            return true;
        }
        from = start + 1;
    }
    false
}
