//! What a schema that reads must also satisfy (the checker's rules W1 to W5 and P1 of SPEC.md): names used once, an `id` field
//! in every class, types and rules that name things the schema has, patterns that are regular expressions.
use crate::fault::{Check, Fault};
use crate::schema::{
    BUILT_IN_TYPES, Class, Enumeration, GateRule, Mark, PATTERN_FORM, Presence, RankDecl, ReferencedRule,
    Rule, Schema, SlotSpec, SlotTable, Summary, TypeKind, compile_pattern,
};
use crate::span::Word;
use crate::suggest::did_you_mean;
use crate::wording;
use std::collections::{BTreeMap, BTreeSet};

/// What a gate rule's `Expected:` line says of the field it goes through, and of the field it asks about.
const A_CLASS: &str = "a field whose type is a class.";
const AN_ENUM: &str = "a field whose type is an enum.";

/// Every fault of the schema, in file order.
pub(crate) fn validate(file: usize, schema: &Schema) -> Vec<Fault> {
    let mut faults = name_faults(file, schema);
    for class in &schema.classes {
        faults.extend(class_faults(file, schema, class));
    }
    for rule in &schema.rules {
        faults.extend(rule_faults(file, schema, rule));
    }
    for rule in &schema.referenced_rules {
        faults.extend(referenced_rule_faults(file, schema, rule));
    }
    for table in &schema.slot_tables {
        faults.extend(slot_table_faults(file, schema, table));
    }
    for rule in &schema.gate_rules {
        faults.extend(gate_rule_faults(file, schema, rule));
    }
    for (index, summary) in schema.summaries.iter().enumerate() {
        faults.extend(repeated_summary(file, &schema.summaries[..index], summary));
        faults.extend(by_enum(file, schema, &summary.class, &summary.by_field, "summary").err());
    }
    for (index, rank) in schema.ranks.iter().enumerate() {
        faults.extend(rank_faults(file, schema, rank, &schema.ranks[..index]));
    }
    faults.sort_by_key(|fault| (fault.span.line, fault.span.col));
    faults
}

/// The class and the enum field that a summary or a rank goes by (`noun` says which); `Err` is the fault when the class or the
/// field is not there or the field is not an enum.
fn by_enum<'a>(
    file: usize,
    schema: &'a Schema,
    class_word: &Word,
    by_field: &Word,
    noun: &str,
) -> Result<(&'a Class, &'a Enumeration), Fault> {
    let class = schema
        .class(&class_word.text)
        .ok_or_else(|| wording::unknown_class(file, schema, class_word))?;
    let field = class
        .field(&by_field.text)
        .ok_or_else(|| wording::unknown_field(file, class, by_field))?;
    let Some(TypeKind::Enum(enumeration)) = schema.kind_of(&field.ty.text) else {
        let sentence = format!(
            "The field `{}` of {} is not an enum, so a {noun} cannot go by it.",
            by_field.text, class.name.text
        );
        return Err(Fault::syntax(
            file,
            by_field.span,
            sentence,
            "a field whose type is an enum.",
        ));
    };
    // an instance with no line of the field would escape the rule, so the field is present once
    let single = field.mark == Mark::One;
    if !single {
        let sentence = format!(
            "The field `{}` of {} is not a single required value, so a {noun} cannot go by it.",
            by_field.text, class.name.text
        );
        return Err(Fault::syntax(
            file,
            by_field.span,
            sentence,
            "a field with no mark.",
        ));
    }
    Ok((class, enumeration))
}

/// A second `summary` of a class would print its line twice (`earlier` are the summaries before this one).
fn repeated_summary(file: usize, earlier: &[Summary], summary: &Summary) -> Option<Fault> {
    let first = earlier
        .iter()
        .find(|each| each.class.text == summary.class.text)?;
    let sentence = format!(
        "The class {} already has a summary (line {}).",
        summary.class.text, first.class.span.line
    );
    Some(Fault::syntax(
        file,
        summary.class.span,
        sentence,
        "one summary for each class.",
    ))
}

/// The static checks of a rank declaration: what `by_enum` checks, one declaration for each class, every value of `allow` and
/// `require` a value of the enum, and every value of `require` also in `allow`. `earlier` are the declarations before this one.
fn rank_faults(file: usize, schema: &Schema, rank: &RankDecl, earlier: &[RankDecl]) -> Vec<Fault> {
    let mut faults = Vec::new();
    if let Some(first) = earlier.iter().find(|each| each.class.text == rank.class.text) {
        let sentence = format!(
            "The class {} already has a rank (line {}).",
            rank.class.text, first.line
        );
        faults.push(Fault::syntax(
            file,
            rank.class.span,
            sentence,
            "one rank for each class.",
        ));
    }
    let found = by_enum(file, schema, &rank.class, &rank.by_field, "rank");
    let enumeration = match found {
        Ok((_, enumeration)) => enumeration,
        Err(fault) => {
            faults.push(fault);
            return faults;
        }
    };
    for value in rank.allow.iter().chain(&rank.require) {
        if !enumeration.values.iter().any(|each| each.text == value.text) {
            faults.push(wording::unknown_value(file, enumeration, value));
        }
    }
    for value in &rank.require {
        let known = enumeration.values.iter().any(|each| each.text == value.text);
        if known && !rank.allow.iter().any(|each| each.text == value.text) {
            let sentence = format!("`{}` is in `require` but not in `allow`.", value.text);
            faults.push(Fault::syntax(
                file,
                value.span,
                sentence,
                "every `require` value is also in `allow`.",
            ));
        }
    }
    faults
}

/// The static checks of a gate rule: its class and condition, `ref_field` (a reference to some class), and `target_field` (an enum
/// field of that class) with `target_value` (one of its values).
fn gate_rule_faults(file: usize, schema: &Schema, rule: &GateRule) -> Vec<Fault> {
    let Some(class) = schema.class(&rule.class.text) else {
        return vec![wording::unknown_class(file, schema, &rule.class)];
    };
    let mut faults = Vec::new();
    if class.field(&rule.when_field.text).is_none() {
        faults.push(wording::unknown_field(file, class, &rule.when_field));
    }
    let bad_value = condition_value_fault(file, schema, class, &rule.when_field, &rule.value);
    faults.extend(bad_value);
    let Some(field) = class.field(&rule.ref_field.text) else {
        faults.push(wording::unknown_field(file, class, &rule.ref_field));
        return faults;
    };
    let Some(TypeKind::Class(target)) = schema.kind_of(&field.ty.text) else {
        let sentence = format!(
            "The field `{}` of {} is not a reference, so a rule cannot go through it.",
            rule.ref_field.text, class.name.text
        );
        faults.push(Fault::syntax(file, rule.ref_field.span, sentence, A_CLASS));
        return faults;
    };
    let Some(field) = target.field(&rule.target_field.text) else {
        faults.push(wording::unknown_field(file, target, &rule.target_field));
        return faults;
    };
    // the gate reads one value of the field, so the field is present once
    let target_single = field.mark == Mark::One;
    if !target_single {
        let sentence = format!(
            "The field `{}` of {} is not a single required value, so a rule cannot ask for it.",
            rule.target_field.text, target.name.text
        );
        faults.push(Fault::syntax(
            file,
            rule.target_field.span,
            sentence,
            "a field with no mark.",
        ));
    }
    if let Some(TypeKind::Enum(target_enum)) = schema.kind_of(&field.ty.text) {
        if !target_enum
            .values
            .iter()
            .any(|each| each.text == rule.target_value.text)
        {
            faults.push(wording::unknown_value(file, target_enum, &rule.target_value));
        }
    } else {
        let sentence = format!(
            "The field `{}` of {} is not an enum, so a rule cannot ask for one of its values.",
            rule.target_field.text, target.name.text
        );
        faults.push(Fault::syntax(file, rule.target_field.span, sentence, AN_ENUM));
    }
    faults
}

/// An enum or class named like a built-in type or like another enum or class.
fn name_faults(file: usize, schema: &Schema) -> Vec<Fault> {
    let mut first_line: BTreeMap<&str, usize> = BTreeMap::new();
    let mut faults = Vec::new();
    let names = schema
        .enums
        .iter()
        .map(|e| &e.name)
        .chain(schema.classes.iter().map(|c| &c.name));
    for name in names {
        let sentence = if BUILT_IN_TYPES.contains(&name.text.as_str()) {
            Some(format!("`{}` is the name of a built-in type.", name.text))
        } else {
            first_line.insert(&name.text, name.span.line).map(|line| {
                format!(
                    "`{}` is already the name of an enum or class (line {line}).",
                    name.text
                )
            })
        };
        if let Some(sentence) = sentence {
            faults.push(Fault::syntax(
                file,
                name.span,
                sentence,
                "each enum and class has a name of its own.",
            ));
        }
    }
    faults
}

fn class_faults(file: usize, schema: &Schema, class: &Class) -> Vec<Fault> {
    let mut faults = Vec::new();
    if class.id_field().is_none() {
        let sentence = format!("The class {} has no `id` field.", class.name.text);
        faults.push(
            Fault::new(Check::MissingField, file, class.name.span, sentence)
                .note("Expected: a field line `id  identifier`."),
        );
    }
    let mut seen = BTreeSet::new();
    for field in &class.fields {
        if !seen.insert(field.name.text.as_str()) {
            let sentence = format!(
                "The class {} has the field `{}` twice.",
                class.name.text, field.name.text
            );
            faults.push(Fault::syntax(
                file,
                field.name.span,
                sentence,
                "each field once in a class.",
            ));
        }
        if schema.kind_of(&field.ty.text).is_none() {
            faults.push(unknown_type(file, schema, &field.ty));
        }
        // rule P1: a pattern is a regular expression, on its own and inside `^(?:...)$`
        if let Some(pattern) = &field.pattern
            && compile_pattern(&pattern.source).is_none()
        {
            faults.push(Fault::syntax(
                file,
                pattern.span,
                "This is not a pattern the language can read.",
                PATTERN_FORM,
            ));
        }
    }
    faults
}

fn unknown_type(file: usize, schema: &Schema, word: &crate::span::Word) -> Fault {
    let names: Vec<&str> = BUILT_IN_TYPES
        .into_iter()
        .chain(schema.enums.iter().map(|e| e.name.text.as_str()))
        .chain(schema.classes.iter().map(|c| c.name.text.as_str()))
        .collect();
    let sentence = format!("No type, enum or class is called `{}`.", word.text);
    Fault::new(Check::UnknownClass, file, word.span, sentence)
        .note(format!("Types: {}", names.join(", ")))
        .maybe_note(did_you_mean(&word.text, &names))
}

fn rule_faults(file: usize, schema: &Schema, rule: &Rule) -> Vec<Fault> {
    let Some(class) = schema.class(&rule.class.text) else {
        return vec![wording::unknown_class(file, schema, &rule.class)];
    };
    let mut faults: Vec<Fault> = [&rule.when_field, &rule.then_field]
        .into_iter()
        .filter(|word| class.field(&word.text).is_none())
        .map(|word| {
            let fault = wording::unknown_field(file, class, word);
            // `then not empty` reads as the field `not` that must be empty (SPEC.md 3.1); a field that is not there is the
            // likely sign of a name left out
            if rule.presence == Presence::Empty
                && word.span.col == rule.then_field.span.col
                && word.text == "not"
            {
                fault.note("Did you leave out the field name before `not empty`?")
            } else {
                fault
            }
        })
        .collect();
    faults.extend(condition_value_fault(
        file,
        schema,
        class,
        &rule.when_field,
        &rule.value,
    ));
    faults
}

/// A condition value that is not a value of the enum the condition's field has (rule W5).
fn condition_value_fault(
    file: usize,
    schema: &Schema,
    class: &Class,
    when_field: &Word,
    value: &Word,
) -> Option<Fault> {
    let Some(TypeKind::Enum(enumeration)) = class
        .field(&when_field.text)
        .and_then(|field| schema.kind_of(&field.ty.text))
    else {
        return None;
    };
    let known = enumeration.values.iter().any(|each| each.text == value.text);
    (!known).then(|| wording::unknown_value(file, enumeration, value))
}

/// The static checks of a referenced-by rule: its class, its condition, the other class and its field (which must refer to the
/// rule's class), and the field that excuses the rule.
fn referenced_rule_faults(file: usize, schema: &Schema, rule: &ReferencedRule) -> Vec<Fault> {
    let Some(class) = schema.class(&rule.class.text) else {
        return vec![wording::unknown_class(file, schema, &rule.class)]; // the rules own class
    };
    let mut faults: Vec<Fault> = [Some(&rule.when_field), rule.escape_field.as_ref()]
        .into_iter()
        .flatten()
        .filter(|word| class.field(&word.text).is_none())
        .map(|word| wording::unknown_field(file, class, word))
        .collect();
    faults.extend(condition_value_fault(
        file,
        schema,
        class,
        &rule.when_field,
        &rule.value,
    ));
    match schema.class(&rule.other_class.text) {
        None => faults.push(wording::unknown_class(file, schema, &rule.other_class)),
        Some(other) => match other.field(&rule.other_field.text) {
            None => faults.push(wording::unknown_field(file, other, &rule.other_field)),
            Some(field) if field.ty.text != class.name.text => {
                faults.push(not_a_reference(file, other, class, &rule.other_field));
            }
            Some(_) => {}
        },
    }
    faults
}

/// A field that is named as a reference to a class and is not one.
fn not_a_reference(file: usize, other: &Class, target: &Class, word: &Word) -> Fault {
    let references: Vec<&str> = other
        .fields
        .iter()
        .filter(|field| field.ty.text == target.name.text)
        .map(|field| field.name.text.as_str())
        .collect();
    let note = if references.is_empty() {
        format!(
            "{} has no field that refers to {}.",
            other.name.text, target.name.text
        )
    } else {
        format!(
            "Fields of {} that refer to {}: {}",
            other.name.text,
            target.name.text,
            references.join(", ")
        )
    };
    let sentence = format!(
        "The field `{}` of {} is not a reference to {}.",
        word.text, other.name.text, target.name.text
    );
    Fault::new(Check::UnknownField, file, word.span, sentence).note(note)
}

/// The static checks of a slot table: its class, its `by` field (an enum), its slots (optional fields of the class, each once),
/// and its lines (one for each value of the enum, listing only slots of the group, `at least` within the group's size).
fn slot_table_faults(file: usize, schema: &Schema, table: &SlotTable) -> Vec<Fault> {
    let Some(class) = schema.class(&table.class.text) else {
        return vec![wording::unknown_class(file, schema, &table.class)];
    };
    let mut faults = Vec::new();
    let enumeration = match class.field(&table.by_field.text) {
        None => {
            faults.push(wording::unknown_field(file, class, &table.by_field));
            None
        }
        Some(field) => {
            if let Some(TypeKind::Enum(enumeration)) = schema.kind_of(&field.ty.text) {
                Some(enumeration)
            } else {
                let sentence = format!(
                    "The field `{}` of {} is not an enum, so a slot table cannot go by it.",
                    table.by_field.text, class.name.text
                );
                faults.push(Fault::syntax(
                    file,
                    table.by_field.span,
                    sentence,
                    "a field whose type is an enum.",
                ));
                None
            }
        }
    };
    if let Some(field) = class.field(&table.by_field.text)
        && enumeration.is_some()
        && field.mark != Mark::One
    {
        let sentence = format!(
            "The field `{}` of {} is not a single required value, so a slot table cannot go by it.",
            table.by_field.text, class.name.text
        );
        faults.push(Fault::syntax(
            file,
            table.by_field.span,
            sentence,
            "a field with no mark.",
        ));
    }
    faults.extend(group_faults(file, class, table));
    faults.extend(line_faults(file, table, enumeration));
    faults
}

/// The slots of a table: each a field of the class, optional, and named once.
fn group_faults(file: usize, class: &Class, table: &SlotTable) -> Vec<Fault> {
    let mut faults = Vec::new();
    let mut seen = BTreeSet::new();
    for slot in &table.group {
        if !seen.insert(slot.text.as_str()) {
            let sentence = format!("`{}` is listed twice in the slot group.", slot.text);
            faults.push(Fault::syntax(file, slot.span, sentence, "each slot once."));
            continue;
        }
        match class.field(&slot.text) {
            None => faults.push(wording::unknown_field(file, class, slot)),
            Some(field) if field.mark != Mark::Optional => {
                let sentence = format!(
                    "The slot `{}` of {} is not optional; mark it `?` in the class.",
                    slot.text, class.name.text
                );
                faults.push(Fault::syntax(file, slot.span, sentence, "a field marked `?`."));
            }
            Some(_) => {}
        }
    }
    faults
}

/// The lines of a table against its enum and its group: a known value, once; known slots; a number of slots that the group has;
/// and every value of the enum has its line.
fn line_faults(file: usize, table: &SlotTable, enumeration: Option<&Enumeration>) -> Vec<Fault> {
    let mut faults = Vec::new();
    let mut seen = BTreeSet::new();
    let names = format!("{} by {}", table.class.text, table.by_field.text);
    for line in &table.lines {
        let known = enumeration.is_none_or(|e| e.values.iter().any(|value| value.text == line.value.text));
        if let Some(e) = enumeration.filter(|_| !known) {
            faults.push(wording::unknown_value(file, e, &line.value));
        } else if !seen.insert(line.value.text.as_str()) {
            let sentence = format!(
                "The slot table for {names} has two lines for `{}`.",
                line.value.text
            );
            faults.push(
                Fault::new(Check::RepeatedField, file, line.value.span, sentence)
                    .note("Expected: one line for each value of the enum."),
            );
        }
        faults.extend(spec_faults(file, table, &line.spec));
    }
    for value in enumeration.iter().flat_map(|e| &e.values) {
        if !table.lines.iter().any(|line| line.value.text == value.text) {
            let sentence = format!("The slot table for {names} has no line for `{}`.", value.text);
            faults.push(
                Fault::new(Check::MissingField, file, table.header, sentence)
                    .note("Expected: one line for each value of the enum."),
            );
        }
    }
    faults
}

/// What one line asks: the slots it lists are slots of the group, and `at least` is a number the group can reach.
fn spec_faults(file: usize, table: &SlotTable, spec: &SlotSpec) -> Vec<Fault> {
    let size = table.group.len();
    match spec {
        SlotSpec::Only(slots) => {
            let mut faults = repeated_slots(file, slots);
            faults.extend(unlisted_slots(file, table, slots));
            faults
        }
        SlotSpec::AtLeast { count, span } if *count < 1 || *count > size => {
            let noun = if size == 1 { "slot" } else { "slots" };
            let sentence = format!(
                "`at least {count}` is out of range; the table has {size} {noun}, so the number is 1 to {size}."
            );
            vec![Fault::syntax(
                file,
                *span,
                sentence,
                "a number from 1 to the number of slots.",
            )]
        }
        SlotSpec::None | SlotSpec::AtLeast { .. } => Vec::new(),
    }
}

/// A slot listed twice on one line.
fn repeated_slots(file: usize, slots: &[Word]) -> Vec<Fault> {
    let mut seen = BTreeSet::new();
    slots
        .iter()
        .filter(|slot| !seen.insert(slot.text.as_str()))
        .map(|slot| {
            let sentence = format!("`{}` is listed twice in the slot line.", slot.text);
            Fault::syntax(file, slot.span, sentence, "each slot once on a line.")
        })
        .collect()
}

/// Slots on a line that the table's group does not have.
fn unlisted_slots(file: usize, table: &SlotTable, slots: &[Word]) -> Vec<Fault> {
    let members: Vec<&str> = table.group.iter().map(|member| member.text.as_str()).collect();
    slots
        .iter()
        .filter(|slot| !members.contains(&slot.text.as_str()))
        .map(|slot| {
            Fault::new(
                Check::UnknownField,
                file,
                slot.span,
                format!("`{}` is not a slot of this table.", slot.text),
            )
            .note(format!("Slots: {}", members.join(", ")))
        })
        .collect()
}
