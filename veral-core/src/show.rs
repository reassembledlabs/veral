//! `veral show` (SPEC.md section 11): each requirement of the data as one EARS sentence, in file order. A tool, not grammar: it reads
//! the fields of the requirements schema by name and adds no syntax to the language. The sentence, the derived priority and the
//! verifying scenarios are also what `veral emit` (SPEC.md section 12) and `veral lint` (section 13) read.
use crate::data::{Block, DataFile};
use crate::schema::{Class, Field, Mark, Schema, TypeKind};
use std::fmt::{self, Write};

/// What a command that reads requirements needs of the schema; `command` is `show` or `lint`.
pub(crate) fn shape(command: &str) -> String {
    format!(
        "veral {command} needs a schema with a class Requirement (fields system, obligation, response and status, each with no mark), \
a class Scenario (field verifies), and a class for the system that has a field word with no mark."
    )
}

/// The clauses of an EARS sentence, in their order, with the slot that holds each one.
const CLAUSES: [(&str, &str); 4] = [
    ("where", "where"),
    ("while", "while"),
    ("when", "when"),
    ("if", "if"),
];

/// The text of the first line of a field in a block.
pub(crate) fn value<'a>(block: &'a Block, name: &str) -> Option<&'a str> {
    block
        .fields
        .iter()
        .find(|line| line.name.text == name)
        .map(|line| line.value.text.as_str())
}

/// A field of the class that has no mark: exactly one line, so `show` never prints a gap or an empty status.
fn required<'a>(class: &'a Class, name: &str) -> Option<&'a Field> {
    class.field(name).filter(|field| field.mark == Mark::One)
}

/// The class of the requirements' `system` field, when the schema has the shape `show` reads.
fn system_class(schema: &Schema) -> Option<&str> {
    let requirement = schema.class("Requirement")?;
    for name in ["obligation", "response", "status"] {
        required(requirement, name)?;
    }
    schema.class("Scenario")?.field("verifies")?;
    let system = required(requirement, "system")?;
    required(schema.class(&system.ty.text)?, "word")?;
    Some(&system.ty.text)
}

/// Whether the schema has the shape that `veral show` and `veral lint` read.
pub(crate) fn has_shape(schema: &Schema) -> bool {
    system_class(schema).is_some()
}

/// The ids of the scenarios that name the requirement in `verifies`, in file order.
pub(crate) fn verifiers<'a>(files: &'a [DataFile], id: &str) -> Vec<&'a str> {
    files
        .iter()
        .flat_map(|data| &data.blocks)
        .filter(|block| block.class.text == "Scenario")
        .filter(|scenario| {
            scenario
                .fields
                .iter()
                .any(|line| line.name.text == "verifies" && line.value.text == id)
        })
        .map(|scenario| scenario.id.text.as_str())
        .collect()
}

/// Whether the schema has the class `Scenario` with a field `verifies`, so that a requirement can have verifying scenarios.
pub(crate) fn has_scenarios(schema: &Schema) -> bool {
    schema
        .class("Scenario")
        .is_some_and(|class| class.field("verifies").is_some())
}

/// The sentence of one `Requirement` block; `None` when the schema lacks the shape `show` reads.
pub(crate) fn requirement_sentence(
    schema: &Schema,
    files: &[DataFile],
    requirement: &Block,
) -> Option<String> {
    let system_class = system_class(schema)?;
    Some(sentence_of(files, system_class, requirement))
}

/// The sentence of a requirement, with its system shown by the `word` of its Term.
fn sentence_of(files: &[DataFile], system_class: &str, requirement: &Block) -> String {
    let system = value(requirement, "system")
        .and_then(|term| {
            files
                .iter()
                .flat_map(|data| &data.blocks)
                .find(|block| block.class.text == system_class && block.id.text == term)
        })
        .and_then(|term| value(term, "word"))
        .unwrap_or_default();
    sentence(requirement, system)
}

/// One sentence for each `Requirement` block, a line each. `Err` says what the schema lacks.
pub(crate) fn show(schema: &Schema, files: &[DataFile]) -> Result<String, String> {
    let system_class = system_class(schema).ok_or_else(|| shape("show"))?;
    let mut out = String::new();
    for requirement in files
        .iter()
        .flat_map(|data| &data.blocks)
        .filter(|block| block.class.text == "Requirement")
    {
        let id = &requirement.id.text;
        let verifiers = verifiers(files, id);
        let mut notes: Vec<String> = value(requirement, "status")
            .map(str::to_string)
            .into_iter()
            .collect();
        notes.extend(priority(schema, files, requirement).map(|state| state.to_string()));
        if !verifiers.is_empty() {
            notes.push(format!("verified by {}", verifiers.join(" ")));
        }
        let _ = writeln!(
            out,
            "{id} ({}): {}",
            notes.join(", "),
            sentence_of(files, system_class, requirement)
        );
    }
    Ok(out)
}

/// The derived priority of a requirement (SPEC.md 6.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Priority {
    /// The best tier among the adopted instances the requirement `serves`.
    Ranked(u64),
    /// No adopted instance is served, and the best tier among the ranked ones is this.
    Provisional(u64),
    /// No instance served is in a tier.
    Unranked,
}

impl Priority {
    /// The state word of `veral emit`: `ranked`, `provisional` or `unranked`.
    pub(crate) fn state(self) -> &'static str {
        match self {
            Self::Ranked(_) => "ranked",
            Self::Provisional(_) => "provisional",
            Self::Unranked => "unranked",
        }
    }

    /// The tier, when there is one.
    pub(crate) fn tier(self) -> Option<u64> {
        match self {
            Self::Ranked(tier) | Self::Provisional(tier) => Some(tier),
            Self::Unranked => None,
        }
    }
}

impl fmt::Display for Priority {
    /// The words of the `veral show` line: `tier 2`, `tier 2, provisional`, `unranked`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ranked(tier) => write!(f, "tier {tier}"),
            Self::Provisional(tier) => write!(f, "tier {tier}, provisional"),
            Self::Unranked => f.write_str("unranked"),
        }
    }
}

/// The priority of a requirement, derived and never stored (SPEC.md 6.4): the best (lowest) tier among the adopted instances it
/// `serves`; `tier N, provisional` when none is adopted and a ranked one is; `unranked` otherwise. `None` when the schema has no
/// `serves` field that refers to a class with a rank, so that a schema without the outcome layer prints as it did.
pub(crate) fn priority(schema: &Schema, files: &[DataFile], requirement: &Block) -> Option<Priority> {
    let Some(TypeKind::Class(served)) = schema
        .class("Requirement")
        .and_then(|class| class.field("serves"))
        .and_then(|field| schema.kind_of(&field.ty.text))
    else {
        return None;
    };
    let rank = schema.rank_of(&served.name.text)?;
    let blocks = || files.iter().flat_map(|data| &data.blocks);
    let tier_of = |id: &str| -> Option<u64> {
        blocks()
            .find(|block| schema.is_rank_block(&block.class.text) && block.id.text == rank.class.text)?
            .fields
            .iter()
            .find(|line| line.value.text.split(' ').any(|ranked| ranked == id))
            .and_then(|line| line.name.text.parse().ok())
    };
    // an instance counts as adopted when its value is one that the rank declaration requires to be ranked
    let adopted = |id: &str| {
        blocks()
            .find(|block| block.class.text == served.name.text && block.id.text == id)
            .and_then(|block| value(block, &rank.by_field.text))
            .is_some_and(|standing| rank.require.iter().any(|each| each.text == standing))
    };
    let mut best_adopted: Option<u64> = None;
    let mut best_any: Option<u64> = None;
    for line in requirement
        .fields
        .iter()
        .filter(|line| line.name.text == "serves")
    {
        let Some(tier) = tier_of(&line.value.text) else {
            continue;
        };
        best_any = Some(best_any.map_or(tier, |best| best.min(tier)));
        if adopted(&line.value.text) {
            best_adopted = Some(best_adopted.map_or(tier, |best| best.min(tier)));
        }
    }
    Some(match (best_adopted, best_any) {
        (Some(tier), _) => Priority::Ranked(tier),
        (None, Some(tier)) => Priority::Provisional(tier),
        (None, None) => Priority::Unranked,
    })
}

/// `Where a, while b, when c, if d, then the system shall response`: the clauses the requirement has, in EARS order, then the
/// obligation as written. `then` follows an `if` clause only.
fn sentence(requirement: &Block, system: &str) -> String {
    let clauses: Vec<String> = CLAUSES
        .iter()
        .filter_map(|(slot, word)| value(requirement, slot).map(|text| format!("{word} {text}")))
        .collect();
    let main = format!(
        "the {system} {} {}",
        value(requirement, "obligation").unwrap_or_default(),
        value(requirement, "response").unwrap_or_default()
    );
    let text = if clauses.is_empty() {
        main
    } else {
        let join = if value(requirement, "if").is_some() {
            ", then "
        } else {
            ", "
        };
        format!("{}{join}{main}", clauses.join(", "))
    };
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().collect::<String>() + chars.as_str()
    })
}
