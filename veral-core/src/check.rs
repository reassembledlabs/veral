//! The checks of data files against the schema: every fault of every file, each file's faults in file order.
use crate::data::{Block, DataFile, FieldLine};
use crate::fault::{Check, Fault};
use crate::schema::{
    Class, Mark, PLACEHOLDER_MARKER, Presence, RankDecl, ReferencedRule, Rule, Schema, SlotLine, SlotSpec,
    SlotTable, TypeKind,
};
use crate::span::{SourceFile, Span, Word};
use crate::suggest::did_you_mean;
use crate::wording;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// The ids of one class found in the data files: in the order they were met, and where each was first met
/// (file and line).
#[derive(Default)]
struct ClassIds {
    in_order: Vec<String>,
    first_seen: HashMap<String, (usize, usize)>,
}

/// The instances of every class of the schema, across all the data files that were passed.
struct Instances {
    by_class: BTreeMap<String, ClassIds>,
    /// The field lines (name, value) of the first block of each (class, id).
    lines: HashMap<(String, String), Vec<(String, String)>>,
}

impl Instances {
    fn collect(schema: &Schema, files: &[DataFile]) -> Self {
        let mut by_class: BTreeMap<String, ClassIds> = BTreeMap::new();
        let mut lines = HashMap::new();
        for data in files {
            for block in data
                .blocks
                .iter()
                .filter(|block| schema.class(&block.class.text).is_some())
            {
                let ids = by_class.entry(block.class.text.clone()).or_default();
                if !ids.first_seen.contains_key(&block.id.text) {
                    ids.in_order.push(block.id.text.clone());
                    ids.first_seen
                        .insert(block.id.text.clone(), (data.file, block.header.line));
                    lines.insert(
                        (block.class.text.clone(), block.id.text.clone()),
                        block
                            .fields
                            .iter()
                            .map(|line| (line.name.text.clone(), line.value.text.clone()))
                            .collect(),
                    );
                }
            }
        }
        Self { by_class, lines }
    }

    /// The value of the first line of a field in the first block of the instance, when the instance and the line are there.
    fn value_of(&self, class: &str, id: &str, field: &str) -> Option<&str> {
        self.lines
            .get(&(class.to_string(), id.to_string()))?
            .iter()
            .find(|(name, _)| name == field)
            .map(|(_, value)| value.as_str())
    }

    fn ids_of(&self, class: &str) -> &[String] {
        self.by_class
            .get(class)
            .map_or(&[][..], |ids| ids.in_order.as_slice())
    }

    fn first_seen(&self, class: &str, id: &str) -> Option<(usize, usize)> {
        self.by_class.get(class)?.first_seen.get(id).copied()
    }
}

/// What every check reads.
struct Context<'a> {
    schema: &'a Schema,
    instances: Instances,
    sources: &'a [SourceFile],
    /// For each referenced-by rule of the schema, in order: the ids named by some line of the rule's other field in any block of
    /// the rule's other class (every block that was read, finished or not).
    referrers: Vec<BTreeSet<String>>,
}

/// The ids that some instance of the rule's other class names in the rule's other field.
fn referrers_of(rule: &ReferencedRule, files: &[DataFile]) -> BTreeSet<String> {
    files
        .iter()
        .flat_map(|data| &data.blocks)
        .filter(|block| block.class.text == rule.other_class.text)
        .flat_map(|block| &block.fields)
        .filter(|line| line.name.text == rule.other_field.text)
        .map(|line| line.value.text.clone())
        .collect()
}

/// Every fault of the data files. A file's syntax fault, if any, is listed with its check faults, by place.
pub(crate) fn check(schema: &Schema, files: &[DataFile], sources: &[SourceFile]) -> Vec<Fault> {
    let context = Context {
        schema,
        instances: Instances::collect(schema, files),
        sources,
        referrers: schema
            .referenced_rules
            .iter()
            .map(|rule| referrers_of(rule, files))
            .collect(),
    };
    let rank_faults = rank_failures(&context, files);
    let mut all = Vec::new();
    for data in files {
        let mut faults: Vec<Fault> = data
            .blocks
            .iter()
            .flat_map(|block| check_block(&context, data.file, block))
            .chain(data.faults.iter().cloned())
            .chain(
                rank_faults
                    .iter()
                    .filter(|fault| fault.file == data.file)
                    .cloned(),
            )
            .collect();
        faults.sort_by_key(|fault| (fault.span.line, fault.span.col));
        all.extend(faults);
    }
    all
}

fn check_block(context: &Context, file: usize, block: &Block) -> Vec<Fault> {
    // a rank block is read by `rank_failures`, not as an item of a class
    if context.schema.is_rank_block(&block.class.text) {
        return Vec::new();
    }
    let Some(class) = context.schema.class(&block.class.text) else {
        return vec![wording::unknown_class(file, context.schema, &block.class)];
    };
    let mut faults: Vec<Fault> = check_id(context, file, class, block).into_iter().collect();
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for line in &block.fields {
        faults.extend(check_line(context, file, class, line, &mut counts));
    }
    if block.complete {
        faults.extend(missing_fields(file, class, block));
        faults.extend(rule_failures(context, file, class, block));
        faults.extend(referenced_failures(context, file, class, block));
        faults.extend(gate_failures(context, file, class, block));
        faults.extend(slot_failures(context, file, class, block));
    }
    faults
}

/// The id is the header's second word. It must match the class's pattern, and no other block of the class has it.
fn check_id(context: &Context, file: usize, class: &Class, block: &Block) -> Option<Fault> {
    let id = &block.id;
    let id_field = class.id_field()?;
    let matches = id_is_valid(context.schema, class, &id.text);
    let sentence = format!("`{}` is not a valid id for a {}.", id.text, class.name.text);
    if !matches {
        let expected = match &id_field.pattern {
            Some(pattern) => format!(
                "Expected: an id that matches /{}/ (schema line {})",
                pattern.source, id_field.name.span.line
            ),
            None => "Expected: an id of letters, digits, `-` and `_`.".to_string(),
        };
        return Some(
            Fault::new(Check::BadId, file, id.span, sentence)
                .note(expected)
                .maybe_note(id_examples(context, class)),
        );
    }
    let first = context.instances.first_seen(&class.name.text, &id.text)?;
    if first == (file, block.header.line) {
        return None;
    }
    let first_file = context
        .sources
        .get(first.0)
        .map_or("another file", |source| source.name.as_str());
    let sentence = format!(
        "`{}` is already the id of a {} (line {} of {first_file}).",
        id.text, class.name.text, first.1
    );
    Some(
        Fault::new(Check::BadId, file, id.span, sentence)
            .note("Expected: each id is used once in its class."),
    )
}

/// Whether the id fits the field's pattern (the whole id, never a part of it), or the plain form when there is no pattern.
fn id_is_valid(schema: &Schema, class: &Class, id: &str) -> bool {
    match schema.id_regexes.get(&class.name.text) {
        Some(regex) => regex.is_match(id),
        None => is_plain_id(id),
    }
}

/// A line that shows up to two valid ids of the class already in use: `Ids look like `R-1` or `R-2`.`
fn id_examples(context: &Context, class: &Class) -> Option<String> {
    let examples: Vec<String> = context
        .instances
        .ids_of(&class.name.text)
        .iter()
        .filter(|id| id_is_valid(context.schema, class, id))
        .take(2)
        .map(|id| format!("`{id}`"))
        .collect();
    if examples.is_empty() {
        None
    } else {
        Some(format!("Ids look like {}.", examples.join(" or ")))
    }
}

/// The id of a class with no pattern: letters, digits, `-` and `_`.
fn is_plain_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// One field line: the field exists, is not repeated unless it may be, and its value fits its type.
fn check_line<'a>(
    context: &Context,
    file: usize,
    class: &'a Class,
    line: &FieldLine,
    counts: &mut BTreeMap<&'a str, usize>,
) -> Vec<Fault> {
    let name = &line.name;
    if name.text == "id" {
        let sentence = "An id is written on the first line of a block, not as a field.";
        return vec![
            Fault::new(Check::UnknownField, file, name.span, sentence).note(wording::fields_of(class)),
        ];
    }
    let Some(field) = class.field(&name.text) else {
        return vec![wording::unknown_field(file, class, name)];
    };
    let mut faults = Vec::new();
    let seen = counts.entry(field.name.text.as_str()).or_insert(0);
    *seen += 1;
    if *seen > 1 && !field.mark.allows_many() {
        let sentence = format!("`{}` is given more than once, but it takes one value.", name.text);
        let expected = "Expected: one line. Mark the field `*` or `+` in the schema to allow several.";
        faults.push(Fault::new(Check::RepeatedField, file, name.span, sentence).note(expected));
    }
    match context.schema.kind_of(&field.ty.text) {
        Some(TypeKind::Enum(enumeration))
            if !enumeration
                .values
                .iter()
                .any(|value| value.text == line.value.text) =>
        {
            faults.push(wording::unknown_value(file, enumeration, &line.value).with_more(&line.continued));
        }
        Some(TypeKind::Class(target))
            if context
                .instances
                .first_seen(&target.name.text, &line.value.text)
                .is_none() =>
        {
            faults.push(unknown_term(context, file, target, &line.value).with_more(&line.continued));
        }
        _ => {}
    }
    faults
}

fn unknown_term(context: &Context, file: usize, target: &Class, value: &Word) -> Fault {
    let class = &target.name.text;
    let ids: Vec<&str> = context
        .instances
        .ids_of(class)
        .iter()
        .map(String::as_str)
        .collect();
    let fault = Fault::new(
        Check::UnknownTerm,
        file,
        value.span,
        format!("No {class} is called `{}`.", value.text),
    );
    if ids.is_empty() {
        fault.note(format!("No {class} is defined in the files given."))
    } else {
        fault
            .note(format!("Defined {class} ids: {}", ids.join(", ")))
            .maybe_note(did_you_mean(&value.text, &ids))
    }
}

/// A required field (no mark, or `+`) that the block has no line for. The header line is marked.
fn missing_fields(file: usize, class: &Class, block: &Block) -> Vec<Fault> {
    class
        .fields
        .iter()
        .filter(|field| field.mark.is_required() && field.name.text != "id")
        .filter(|field| !block.fields.iter().any(|line| line.name.text == field.name.text))
        .map(|field| {
            let name = &field.name.text;
            let sentence = format!("{} {} has no `{name}` line.", class.name.text, block.id.text);
            let amount = if field.mark == Mark::OneOrMore {
                "at least one"
            } else {
                "one"
            };
            let note = format!(
                "The schema needs {amount} `{name}` line (schema line {}).",
                field.name.span.line
            );
            Fault::new(Check::MissingField, file, block.header, sentence).note(note)
        })
        .collect()
}

/// A rule whose condition holds in the block and whose field is empty. The line that makes the condition hold is marked.
fn rule_failures(context: &Context, file: usize, class: &Class, block: &Block) -> Vec<Fault> {
    let mut faults = Vec::new();
    for rule in context
        .schema
        .rules
        .iter()
        .filter(|rule| rule.class.text == class.name.text)
    {
        let (when, then) = (&rule.when_field.text, &rule.then_field.text);
        let Some(holding) = block
            .fields
            .iter()
            .find(|line| line.name.text == *when && line.value.text == rule.value.text)
        else {
            continue;
        };
        if rule.presence == Presence::NotPlaceholder {
            let Some(placeholder) = block
                .fields
                .iter()
                .find(|line| line.name.text == *then && line.value.text.contains(PLACEHOLDER_MARKER))
            else {
                continue;
            };
            let sentence = format!(
                "{} {} is {}, so its `{then}` must be in someone's own words; it still holds a placeholder.",
                class.name.text, block.id.text, rule.value.text
            );
            faults.push(
                Fault::new(Check::RuleFailed, file, holding.line, sentence)
                    .with_more(&[placeholder.line])
                    .note(format!("The rule (schema line {}):", rule.line))
                    .note(format!("    {}", rule.text))
                    .note(remedy(context.schema, class, rule)),
            );
            continue;
        }
        let has_then = block.fields.iter().any(|line| line.name.text == *then);
        let sentence = match (rule.presence, has_then) {
            (Presence::NotEmpty, false) => format!(
                "{} {} breaks a rule: its {when} is {} but it has no {then}.",
                class.name.text, block.id.text, rule.value.text
            ),
            (Presence::Empty, true) => format!(
                "{} {} breaks a rule: its {when} is {}, so it must have no `{then}` line.",
                class.name.text, block.id.text, rule.value.text
            ),
            _ => continue,
        };
        // a rule that wants a field empty marks the first line of that field too (the line to act on)
        let offending: Vec<Span> = block
            .fields
            .iter()
            .find(|line| rule.presence == Presence::Empty && line.name.text == *then)
            .map(|line| line.line)
            .into_iter()
            .collect();
        faults.push(
            Fault::new(Check::RuleFailed, file, holding.line, sentence)
                .with_more(&offending)
                .note(format!("The rule (schema line {}):", rule.line))
                .note(format!("    {}", rule.text))
                .note(remedy(context.schema, class, rule)),
        );
    }
    faults
}

/// What to do about a failed rule: add the field (or take it away, for a rule that wants it empty), or set the condition's field
/// to one of the enum's other values.
fn remedy(schema: &Schema, class: &Class, rule: &Rule) -> String {
    let then = &rule.then_field.text;
    let action = match rule.presence {
        Presence::NotEmpty => format!("Add a `{then}` line"),
        Presence::Empty => format!("Remove the `{then}` line"),
        Presence::NotPlaceholder => format!("Replace the placeholder in `{then}`"),
    };
    remedy_with(schema, class, (&rule.when_field.text, &rule.value.text), &action)
}

/// `action`, then: set the field to one of the other values of its enum (or just change it, when it is not an enum).
fn remedy_with(schema: &Schema, class: &Class, (when, value): (&str, &str), action: &str) -> String {
    let others: Vec<&str> = match class.field(when).and_then(|field| schema.kind_of(&field.ty.text)) {
        Some(TypeKind::Enum(enumeration)) => enumeration
            .values
            .iter()
            .map(|each| each.text.as_str())
            .filter(|each| *each != value)
            .collect(),
        _ => Vec::new(),
    };
    match others.as_slice() {
        [] => format!("{action}, or change `{when}`."),
        [one] => format!("{action}, or set `{when}` to `{one}`."),
        many => format!("{action}, or set `{when}` to one of: {}.", many.join(", ")),
    }
}

/// A referenced-by rule whose condition holds in the block, with no line of the excusing field and no instance of the other
/// class that names this block. The line that makes the condition hold is marked.
fn referenced_failures(context: &Context, file: usize, class: &Class, block: &Block) -> Vec<Fault> {
    let mut faults = Vec::new();
    for (rule, referrers) in context
        .schema
        .referenced_rules
        .iter()
        .zip(&context.referrers)
        .filter(|(rule, _)| rule.class.text == class.name.text)
    {
        let Some(holding) = block
            .fields
            .iter()
            .find(|line| line.name.text == rule.when_field.text && line.value.text == rule.value.text)
        else {
            continue;
        };
        let excused = rule
            .escape_field
            .as_ref()
            .is_some_and(|escape| block.fields.iter().any(|line| line.name.text == escape.text));
        if excused || referrers.contains(&block.id.text) {
            continue;
        }
        let (other, by) = (&rule.other_class.text, &rule.other_field.text);
        let subject = format!(
            "{} {} is {}, so some {other} must refer to it in `{by}`",
            class.name.text, block.id.text, rule.value.text
        );
        let (sentence, action) = match &rule.escape_field {
            Some(escape) => (
                format!("{subject}, or it needs a `{}` line.", escape.text),
                format!(
                    "Add a `{}` line, or a {other} with a `{by}` line for {}",
                    escape.text, block.id.text
                ),
            ),
            None => (
                format!("{subject}."),
                format!("Add a {other} with a `{by}` line for {}", block.id.text),
            ),
        };
        faults.push(
            Fault::new(Check::RuleFailed, file, holding.line, sentence)
                .note(format!("The rule (schema line {}):", rule.line))
                .note(format!("    {}", rule.text))
                .note(remedy_with(
                    context.schema,
                    class,
                    (&rule.when_field.text, &rule.value.text),
                    &action,
                )),
        );
    }
    faults
}

/// A gate rule whose condition holds in the block: each instance that the block names in the rule's reference field must have the
/// rule's value in the rule's target field. One fault for each instance that has not; the line that makes the condition hold and
/// the line that names the instance are marked. An instance that does not exist is the unknown-term check's fault, not this one's.
fn gate_failures(context: &Context, file: usize, class: &Class, block: &Block) -> Vec<Fault> {
    /// The first line of the block that makes the condition `field = value` hold.
    fn holding_line<'a>(block: &'a Block, field: &str, value: &str) -> Option<&'a FieldLine> {
        block
            .fields
            .iter()
            .find(|line| line.name.text == field && line.value.text == value)
    }
    let mut faults = Vec::new();
    for rule in context
        .schema
        .gate_rules
        .iter()
        .filter(|rule| rule.class.text == class.name.text)
    {
        let Some(holding) = holding_line(block, &rule.when_field.text, &rule.value.text) else {
            continue;
        };
        let Some(TypeKind::Class(target)) = class
            .field(&rule.ref_field.text)
            .and_then(|field| context.schema.kind_of(&field.ty.text))
        else {
            continue;
        };
        let (g, f, v) = (
            &rule.ref_field.text,
            &rule.target_field.text,
            &rule.target_value.text,
        );
        for named in block.fields.iter().filter(|line| line.name.text == *g) {
            let id = &named.value.text;
            // an instance that does not exist is the unknown-term check's fault, and one that the parser stopped inside may lack
            // the line (D0): neither is this rule's
            let Some(actual) = context.instances.value_of(&target.name.text, id, f) else {
                continue;
            };
            if actual == v.as_str() {
                continue;
            }
            let sentence = format!(
                "{} {} is {}, so every {} it {g} must be {v}; {id} is {actual}.",
                class.name.text,
                block.id.text,
                rule.value.text,
                target.name.text.to_lowercase()
            );
            let action = format!("Set `{f}` of {id} to `{v}`, remove the `{g}` line for {id}");
            faults.push(
                Fault::new(Check::RuleFailed, file, holding.line, sentence)
                    .with_more(&[named.line])
                    .note(format!("The rule (schema line {}):", rule.line))
                    .note(format!("    {}", rule.text))
                    .note(remedy_with(
                        context.schema,
                        class,
                        (&rule.when_field.text, &rule.value.text),
                        &action,
                    )),
            );
        }
    }
    faults
}

/// The faults of the `rank <Class>` blocks (SPEC.md 6.4), each in the file of the block or of the instance it is about: a block
/// of a class with no rank declaration, a second block of a class, the faults of the tier lines of the first one, and each
/// instance that the declaration requires to be ranked and that sits in no tier.
fn rank_failures(context: &Context, files: &[DataFile]) -> Vec<Fault> {
    let schema = context.schema;
    let mut faults = Vec::new();
    // the first block of each class: its file and line; and the tier of each id it ranks
    let mut first: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    let mut tiers: BTreeMap<&str, BTreeMap<String, u64>> = BTreeMap::new();
    for data in files {
        for block in data
            .blocks
            .iter()
            .filter(|block| schema.is_rank_block(&block.class.text))
        {
            let class = block.id.text.as_str();
            let Some(rank) = schema.rank_of(class) else {
                faults.push(undeclared_rank(schema, data.file, block));
                continue;
            };
            if let Some((first_file, first_line)) = first.get(class) {
                let name = context
                    .sources
                    .get(*first_file)
                    .map_or("another file", |source| source.name.as_str());
                let sentence = format!(
                    "There is more than one `rank {class}` block; the first is at line {first_line} of {name}. Keep one block."
                );
                faults.push(Fault::new(
                    Check::RepeatedField,
                    data.file,
                    block.header,
                    sentence,
                ));
                continue;
            }
            first.insert(class, (data.file, block.header.line));
            let ranked = tiers.entry(class).or_default();
            faults.extend(tier_faults(context, data.file, rank, block, ranked));
        }
    }
    for data in files {
        for block in data.blocks.iter().filter(|block| block.complete) {
            let Some(rank) = schema.rank_of(&block.class.text) else {
                continue;
            };
            let class = rank.class.text.as_str();
            let first_block =
                context.instances.first_seen(class, &block.id.text) == Some((data.file, block.header.line));
            let value = block
                .fields
                .iter()
                .find(|line| line.name.text == rank.by_field.text)
                .map(|line| line.value.text.as_str());
            let required = value.is_some_and(|value| rank.require.iter().any(|each| each.text == value));
            let ranked = tiers
                .get(class)
                .is_some_and(|ranked| ranked.contains_key(&block.id.text));
            if first_block && required && !ranked {
                let sentence = format!(
                    "{} is {} but sits in no tier of `rank {class}`; add it to a tier line.",
                    block.id.text,
                    value.unwrap_or_default()
                );
                let note = (!first.contains_key(class)).then(|| {
                    format!("No `rank {class}` block is written; start one with the line `rank {class}`.")
                });
                faults
                    .push(Fault::new(Check::RuleFailed, data.file, block.header, sentence).maybe_note(note));
            }
        }
    }
    faults
}

fn undeclared_rank(schema: &Schema, file: usize, block: &Block) -> Fault {
    let declared: Vec<&str> = schema.ranks.iter().map(|rank| rank.class.text.as_str()).collect();
    let note = if declared.is_empty() {
        "The schema declares no rank.".to_string()
    } else {
        format!("Ranks are declared for: {}.", declared.join(", "))
    };
    Fault::new(
        Check::UnknownClass,
        file,
        block.id.span,
        format!("No rank is declared for `{}` in the schema.", block.id.text),
    )
    .note(note)
    .note(format!(
        "Declare one with a line such as `rank {} by <field>: allow <values>`, or remove this block.",
        block.id.text
    ))
}

/// A tier number: a whole number from 1.
fn tier_number(text: &str) -> Option<u64> {
    if text.is_empty() || !text.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    text.parse::<u64>().ok().filter(|tier| *tier >= 1)
}

/// The tier lines of the first block of a class: each tier number is a whole number from 1, written once and after the smaller
/// ones; each id is an instance of the class, in one tier once, and has a value that the declaration allows. `ranked` collects
/// the tier of each id that was placed.
fn tier_faults(
    context: &Context,
    file: usize,
    rank: &RankDecl,
    block: &Block,
    ranked: &mut BTreeMap<String, u64>,
) -> Vec<Fault> {
    let class = rank.class.text.as_str();
    let mut faults = Vec::new();
    let mut highest = 0;
    let mut written = BTreeSet::new();
    for line in &block.fields {
        let Some(tier) = tier_number(&line.name.text) else {
            let sentence = format!("`{}` is not a tier number.", line.name.text);
            faults.push(Fault::syntax(
                file,
                line.name.span,
                sentence,
                "a whole number from 1, as in `1  O-1 O-4`.",
            ));
            continue;
        };
        if !written.insert(tier) {
            let sentence =
                format!("Tier {tier} is written twice in `rank {class}`; put its ids on one line.");
            faults.push(Fault::new(Check::RepeatedField, file, line.name.span, sentence));
        } else if tier < highest {
            let sentence =
                format!("Tier {tier} comes after tier {highest}; write the tiers in increasing order.");
            faults.push(
                Fault::new(Check::RuleFailed, file, line.name.span, sentence)
                    .note("Tier numbers may skip (1, 3, 7 is fine); they must only increase."),
            );
        }
        highest = highest.max(tier);
        let mut offset = 0;
        for id in line.value.text.split(' ') {
            if !id.is_empty() {
                faults.extend(id_in_tier(
                    context,
                    file,
                    rank,
                    (tier, line),
                    (id, offset),
                    ranked,
                ));
            }
            offset += id.chars().count() + 1;
        }
    }
    faults
}

/// One id of a tier line against the class and the declaration.
fn id_in_tier(
    context: &Context,
    file: usize,
    rank: &RankDecl,
    (tier, line): (u64, &crate::data::FieldLine),
    (id, offset): (&str, usize),
    ranked: &mut BTreeMap<String, u64>,
) -> Option<Fault> {
    let class = rank.class.text.as_str();
    let Some(target) = context.schema.class(class) else {
        return None; // the schema is checked first, so its rank has a class
    };
    if context.instances.first_seen(class, id).is_none() {
        // the bad id is marked, when the value is on one line and so the offset is a column
        let span = if line.continued.is_empty() {
            Span {
                col: line.value.span.col + offset,
                len: id.chars().count(),
                ..line.value.span
            }
        } else {
            line.value.span
        };
        let word = Word {
            text: id.to_string(),
            span,
        };
        return Some(unknown_term(context, file, target, &word));
    }
    if let Some(earlier) = ranked.get(id) {
        let sentence = format!(
            "{id} appears twice in `rank {class}` (tier {earlier} and tier {tier}); keep it in one tier."
        );
        return Some(Fault::new(Check::RepeatedField, file, line.line, sentence));
    }
    ranked.insert(id.to_string(), tier);
    let value = context.instances.value_of(class, id, &rank.by_field.text)?;
    if rank.allow.iter().any(|each| each.text == value) {
        return None;
    }
    let allowed: Vec<&str> = rank.allow.iter().map(|each| each.text.as_str()).collect();
    let sentence = format!("{id} is {value}, so it may not be ranked; remove it from its tier.");
    Some(
        Fault::new(Check::RuleFailed, file, line.line, sentence)
            .note(format!("May be ranked: {}.", allowed.join(", "))),
    )
}

/// The faults of a block against the slot tables of its class: for the value of the table's `by` field, the slots that must have
/// a line, the slots that must have none, or the least number of slots that have one.
fn slot_failures(context: &Context, file: usize, class: &Class, block: &Block) -> Vec<Fault> {
    let mut faults = Vec::new();
    for table in context
        .schema
        .slot_tables
        .iter()
        .filter(|table| table.class.text == class.name.text)
    {
        let Some(by_line) = block
            .fields
            .iter()
            .find(|line| line.name.text == table.by_field.text)
        else {
            continue;
        };
        let Some(line) = table
            .lines
            .iter()
            .find(|line| line.value.text == by_line.value.text)
        else {
            continue;
        };
        let slot_fault = SlotFault {
            context,
            file,
            class,
            block,
            table,
            by_line,
            line,
        };
        faults.extend(slot_fault.faults());
    }
    faults
}

/// One block against one line of a slot table.
struct SlotFault<'a> {
    context: &'a Context<'a>,
    file: usize,
    class: &'a Class,
    block: &'a Block,
    table: &'a SlotTable,
    by_line: &'a FieldLine,
    line: &'a SlotLine,
}

impl SlotFault<'_> {
    fn faults(&self) -> Vec<Fault> {
        let group: Vec<&str> = self.table.group.iter().map(|slot| slot.text.as_str()).collect();
        match &self.line.spec {
            SlotSpec::AtLeast { count, .. } => self.at_least(&group, *count).into_iter().collect(),
            SlotSpec::None => self.forbidden(&group, &[], "no slot"),
            SlotSpec::Only(slots) => {
                let used: Vec<&str> = slots.iter().map(|slot| slot.text.as_str()).collect();
                let mut faults: Vec<Fault> = used
                    .iter()
                    .filter(|slot| self.line_of(slot).is_none())
                    .map(|slot| self.needs(slot))
                    .collect();
                let phrase = format!("{} only", join_words(&quoted(&used), "and"));
                faults.extend(self.forbidden(&group, &used, &phrase));
                faults
            }
        }
    }

    /// The first line of the block for a slot.
    fn line_of(&self, slot: &str) -> Option<&FieldLine> {
        self.block.fields.iter().find(|line| line.name.text == slot)
    }

    /// The start of every message: `Requirement R-4 has pattern unwanted`.
    fn subject(&self) -> String {
        format!(
            "{} {} has {} {}",
            self.class.name.text, self.block.id.text, self.table.by_field.text, self.by_line.value.text
        )
    }

    /// A fault on the `by` line, with the slot line and what to change.
    fn fault(&self, sentence: String, action: &str) -> Fault {
        let when = (
            self.table.by_field.text.as_str(),
            self.by_line.value.text.as_str(),
        );
        Fault::new(Check::RuleFailed, self.file, self.by_line.line, sentence)
            .note(format!("The slot line (schema line {}):", self.line.line))
            .note(format!("    {}", self.line.text))
            .note(remedy_with(self.context.schema, self.class, when, action))
    }

    /// A slot the line lists that the block has no line for.
    fn needs(&self, slot: &str) -> Fault {
        self.fault(
            format!("{}, which needs a `{slot}` line.", self.subject()),
            &format!("Add a `{slot}` line"),
        )
    }

    /// The slots of the group that are not used and that the block has a line for: the offending line is marked too.
    fn forbidden(&self, group: &[&str], kept: &[&str], phrase: &str) -> Vec<Fault> {
        group
            .iter()
            .filter(|slot| !kept.contains(slot))
            .filter_map(|slot| {
                let found = self.line_of(slot)?;
                let sentence = format!(
                    "{}, which uses {phrase}, so it must have no `{slot}` line.",
                    self.subject()
                );
                Some(
                    self.fault(sentence, &format!("Remove the `{slot}` line"))
                        .with_more(&[found.line]),
                )
            })
            .collect()
    }

    /// Fewer than `count` slots of the group have a line.
    fn at_least(&self, group: &[&str], count: usize) -> Option<Fault> {
        let missing: Vec<&str> = group
            .iter()
            .copied()
            .filter(|slot| self.line_of(slot).is_none())
            .collect();
        let present = group.len() - missing.len();
        if present >= count {
            return None;
        }
        let sentence = format!(
            "{}, which needs at least {count} of {}; it has {present}.",
            self.subject(),
            quoted(group).join(", ")
        );
        let action = format!("Add a {} line", join_words(&quoted(&missing), "or"));
        Some(self.fault(sentence, &action))
    }
}

/// Each word in backticks.
fn quoted(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| format!("`{word}`")).collect()
}

/// `a`, `a and b`, `a, b and c`.
fn join_words(items: &[String], last: &str) -> String {
    match items.split_last() {
        Some((end, start)) if !start.is_empty() => format!("{} {last} {end}", start.join(", ")),
        Some((end, _)) => end.clone(),
        None => String::new(),
    }
}
