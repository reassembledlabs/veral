//! What `veral check` says when everything passes: how much was read, what ran and what did not (README, "The command").
use crate::data::DataFile;
use crate::schema::{Schema, TypeKind};
use std::fmt::Write;

/// What no check looks at: the known limits that remain (SPEC.md section 10, L-2 to L-5). Fixed, whatever the schema.
pub(crate) const NOT_CHECKED: &str = "requirements agreeing with each other; slot text matching the glossary; scenarios fitting their requirement; meaning per pattern";

/// `1 problem`, `2 problems`.
pub(crate) fn count(number: usize, noun: &str) -> String {
    if number == 1 {
        format!("1 {noun}")
    } else {
        format!("{number} {noun}s")
    }
}

/// The three lines of a pass: the structure that was read, the checks the schema ran, the checks nothing runs.
pub(crate) fn pass_message(schema: &Schema, files: &[DataFile]) -> String {
    // a rank block orders items; it is not one
    let blocks = || {
        files
            .iter()
            .flat_map(|data| &data.blocks)
            .filter(|block| !schema.is_rank_block(&block.class.text))
    };
    let per_class: Vec<String> = schema
        .classes
        .iter()
        .filter_map(|class| {
            let items = blocks()
                .filter(|block| block.class.text == class.name.text)
                .count();
            (items > 0).then(|| format!("{items} {}", class.name.text))
        })
        .collect();
    format!(
        "structure ok: {} in {} ({})\n{}checked:      {}\nnot checked:  {NOT_CHECKED}\n",
        count(blocks().count(), "item"),
        count(files.len(), "file"),
        per_class.join(", "),
        summary_lines(schema, files),
        checked_parts(schema).join("; ")
    )
}

/// One line for each `summary` of the schema, on every pass: `Class by field:`, then how many instances have each
/// value of the enum field, in the enum's order, values with none left out (`none` when no instance is there).
fn summary_lines(schema: &Schema, files: &[DataFile]) -> String {
    let mut out = String::new();
    for summary in &schema.summaries {
        let Some(enumeration) = schema
            .class(&summary.class.text)
            .and_then(|class| schema.enum_of(class, &summary.by_field.text))
        else {
            continue; // the schema was checked, so this is a summary of a class that has the field
        };
        let value_of =
            |block: &crate::data::Block| first_value(block, &summary.by_field.text).map(str::to_string);
        let instances: Vec<&crate::data::Block> = files
            .iter()
            .flat_map(|data| &data.blocks)
            .filter(|block| block.class.text == summary.class.text)
            .collect();
        let parts: Vec<String> = enumeration
            .values
            .iter()
            .filter_map(|value| {
                let number = instances
                    .iter()
                    .filter(|block| value_of(block).as_deref() == Some(value.text.as_str()))
                    .count();
                (number > 0).then(|| format!("{number} {}", value.text))
            })
            .collect();
        let text = if parts.is_empty() {
            "none".to_string()
        } else {
            parts.join(", ")
        };
        let _ = writeln!(out, "{} by {}: {text}", summary.class.text, summary.by_field.text);
    }
    out
}

/// The text of the first line of a field in a block.
fn first_value<'a>(block: &'a crate::data::Block, field: &str) -> Option<&'a str> {
    block
        .fields
        .iter()
        .find(|line| line.name.text == field)
        .map(|line| line.value.text.as_str())
}

/// The checks this schema made, in plain words: the basic ones that its fields and ids call for, then each kind of rule it has.
/// The pass message joins them with `; `; `veral emit` writes them as a list.
pub(crate) fn checked_parts(schema: &Schema) -> Vec<String> {
    let mut parts = vec!["well-formed".to_string()];
    let has_reference = schema
        .classes
        .iter()
        .flat_map(|class| &class.fields)
        .any(|field| matches!(schema.kind_of(&field.ty.text), Some(TypeKind::Class(_))));
    if has_reference {
        parts.push("references resolve".to_string());
    }
    if schema
        .classes
        .iter()
        .any(|class| class.id_field().is_some_and(|id| id.pattern.is_some()))
    {
        parts.push("ids match their patterns".to_string());
    }
    for (number, noun) in [
        (schema.rules.len(), "if-then rule"),
        (schema.slot_tables.len(), "slot table"),
        (schema.referenced_rules.len(), "referenced-by rule"),
        (schema.gate_rules.len(), "gate rule"),
        (schema.ranks.len(), "rank table"),
    ] {
        if number > 0 {
            parts.push(count(number, noun));
        }
    }
    parts
}
