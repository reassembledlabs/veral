//! The model of SPEC.md section 4: what the parser builds from a schema or a data text, without places. It is what the
//! round-trip test compares (parse, print, parse) and what a later tool would read.
//!
//! Both parse functions read the syntax only (the productions of SPEC.md section 3 and the lexer's rules): none of the checks
//! of SPEC.md section 5 are applied, so a model can hold a pattern that is no regular expression (P1), a duplicate name (W1,
//! W2) or a type that names nothing (W4).
use crate::data;
use crate::fault::Fault;
use crate::message::render;
use crate::schema::{self, Schema, SlotSpec};
pub use crate::schema::{Mark, Presence};
use crate::span::SourceFile;
use std::fmt;

/// An enum: its name and its values, in order.
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct EnumModel {
    /// The name of the enum.
    pub name: String,
    /// Its values.
    pub values: Vec<String>,
}

/// A field of a class.
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct FieldModel {
    /// The name of the field.
    pub name: String,
    /// Its mark.
    pub mark: Mark,
    /// The name of its type, as written.
    pub type_name: String,
    /// The pattern of an `id` field, as written between the slashes.
    pub pattern: Option<String>,
    /// Whether the field is marked `unhashed`.
    pub unhashed: bool,
}

/// A class: its name and its fields, in order.
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct ClassModel {
    /// The name of the class.
    pub name: String,
    /// Its fields.
    pub fields: Vec<FieldModel>,
}

/// A rule: `rule <class>: if <when_field> = <value> then <then_field> (not empty | empty)`.
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct RuleModel {
    /// The class the rule is about.
    pub class: String,
    /// The field of the condition.
    pub when_field: String,
    /// The value of the condition.
    pub value: String,
    /// The field the rule is about when the condition holds.
    pub then_field: String,
    /// Whether that field must have a line (`not empty`) or none (`empty`).
    pub presence: Presence,
}

/// A referenced-by rule: `rule <class>: if <when_field> = <value> then referenced by <other_class>.<other_field> or
/// <escape_field> not empty`.
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct ReferencedRuleModel {
    /// The class the rule is about.
    pub class: String,
    /// The field of the condition.
    pub when_field: String,
    /// The value of the condition.
    pub value: String,
    /// The class whose instances must refer to the rule's instance.
    pub other_class: String,
    /// The field of `other_class` that holds the reference.
    pub other_field: String,
    /// The field of the rule's class whose line excuses the rule; `None` when the rule has no `or` part.
    pub escape_field: Option<String>,
}

/// A gate rule: `rule <class>: if <when_field> = <value> then every <ref_field> has <target_field> = <target_value>`.
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct GateRuleModel {
    /// The class the rule is about.
    pub class: String,
    /// The field of the condition.
    pub when_field: String,
    /// The value of the condition.
    pub value: String,
    /// The reference field of the class whose every instance is asked about.
    pub ref_field: String,
    /// The field of those instances that is asked about.
    pub target_field: String,
    /// The value it must have.
    pub target_value: String,
}

/// A summary: `summary <class> by <by_field>`.
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct SummaryModel {
    /// The class that is counted.
    pub class: String,
    /// The enum field it is counted by.
    pub by_field: String,
}

/// A rank declaration: `rank <class> by <by_field>: allow <values>, require <values>`.
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct RankModel {
    /// The class that is ranked.
    pub class: String,
    /// The enum field that says whether an instance may or must be ranked.
    pub by_field: String,
    /// The values of the field for which an instance may be ranked.
    pub allow: Vec<String>,
    /// The values for which it must be ranked; empty when the line has no `require`.
    pub require: Vec<String>,
}

/// What a line of a slot table asks of the slots.
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub enum SlotSpecModel {
    /// `none`: no slot has a line.
    None,
    /// The listed slots have a line, the rest of the group has none.
    Only(Vec<String>),
    /// `at least <n>`: at least that many slots of the group have a line.
    AtLeast(usize),
}

/// A line of a slot table: the enum value, and what it asks of the slots.
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct SlotLineModel {
    /// The value of the `by` field this line is about.
    pub value: String,
    /// What it asks.
    pub spec: SlotSpecModel,
}

/// A slot table: `slots <class> by <by_field>: <group>` and its lines.
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct SlotTableModel {
    /// The class the table is about.
    pub class: String,
    /// The enum field the lines go by.
    pub by_field: String,
    /// The slots: fields of the class.
    pub group: Vec<String>,
    /// The lines, in order.
    pub lines: Vec<SlotLineModel>,
}

/// A schema, as parsed: the syntax only.
#[derive(Clone, Debug, Default, Hash, PartialEq, Eq)]
pub struct SchemaModel {
    /// The enums, in order.
    pub enums: Vec<EnumModel>,
    /// The classes, in order.
    pub classes: Vec<ClassModel>,
    /// The rules, in order.
    pub rules: Vec<RuleModel>,
    /// The referenced-by rules, in order.
    pub referenced_rules: Vec<ReferencedRuleModel>,
    /// The gate rules, in order.
    pub gate_rules: Vec<GateRuleModel>,
    /// The summaries, in order.
    pub summaries: Vec<SummaryModel>,
    /// The rank declarations, in order.
    pub ranks: Vec<RankModel>,
    /// The slot tables, in order.
    pub slot_tables: Vec<SlotTableModel>,
}

/// A field line of a data block: the name, and the value (a continued value is joined with one space).
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct FieldLineModel {
    /// The name of the field.
    pub name: String,
    /// Its value.
    pub value: String,
}

/// A block of a data file: an instance of a class.
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct BlockModel {
    /// The class named in the header.
    pub class: String,
    /// The id named in the header.
    pub id: String,
    /// The field lines, in order.
    pub fields: Vec<FieldLineModel>,
}

/// A data file, as parsed.
#[derive(Clone, Debug, Default, Hash, PartialEq, Eq)]
pub struct DataModel {
    /// The blocks, in order.
    pub blocks: Vec<BlockModel>,
}

/// One syntax fault: where it is (line and column count from 1, the length is in characters), and what to say about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyntaxFault {
    /// The line of the fault.
    pub line: usize,
    /// The column of the fault.
    pub column: usize,
    /// How many characters the fault marks.
    pub length: usize,
    /// The plain sentence of the message.
    pub sentence: String,
    /// The lines under the marked line: what was expected, a suggestion.
    pub notes: Vec<String>,
}

/// The syntax faults of a text: the parser's first one, if any, then the lexer's, if it stopped. `Display` is the message
/// the command would print for them, with the name of the file the text was given under.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError {
    file: String,
    faults: Vec<SyntaxFault>,
    message: String,
}

impl ParseError {
    fn new(faults: &[Fault], source: &SourceFile) -> Self {
        Self {
            file: source.name.clone(),
            faults: faults
                .iter()
                .map(|fault| SyntaxFault {
                    line: fault.span.line,
                    column: fault.span.col,
                    length: fault.span.len,
                    sentence: fault.sentence.clone(),
                    notes: fault.notes.clone(),
                })
                .collect(),
            message: faults
                .iter()
                .map(|fault| render(fault, source))
                .collect::<Vec<_>>()
                .join("\n\n"),
        }
    }

    /// The name of the file the text was given under.
    #[must_use]
    pub fn file(&self) -> &str {
        &self.file
    }

    /// The faults, in file order. There is at least one.
    #[must_use]
    pub fn faults(&self) -> &[SyntaxFault] {
        &self.faults
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ParseError {}

/// Parses a schema text, syntax only. `name` is the name of the file the text comes from, for the places in the error.
pub fn parse_schema(name: &str, text: &str) -> Result<SchemaModel, ParseError> {
    let source = SourceFile::new(name, text);
    schema::read(0, &source)
        .map(|schema| schema_model(&schema))
        .map_err(|faults| ParseError::new(&faults, &source))
}

/// Parses a data text, syntax only. `name` is the name of the file the text comes from, for the places in the error. On a fault
/// the blocks before it are not returned.
pub fn parse_data(name: &str, text: &str) -> Result<DataModel, ParseError> {
    let source = SourceFile::new(name, text);
    let file = data::load(0, &source);
    if !file.faults.is_empty() {
        return Err(ParseError::new(&file.faults, &source));
    }
    let blocks = file
        .blocks
        .iter()
        .map(|block| BlockModel {
            class: block.class.text.clone(),
            id: block.id.text.clone(),
            fields: block
                .fields
                .iter()
                .map(|line| FieldLineModel {
                    name: line.name.text.clone(),
                    value: line.value.text.clone(),
                })
                .collect(),
        })
        .collect();
    Ok(DataModel { blocks })
}

fn gate_rule_models(schema: &Schema) -> Vec<GateRuleModel> {
    schema
        .gate_rules
        .iter()
        .map(|rule| GateRuleModel {
            class: rule.class.text.clone(),
            when_field: rule.when_field.text.clone(),
            value: rule.value.text.clone(),
            ref_field: rule.ref_field.text.clone(),
            target_field: rule.target_field.text.clone(),
            target_value: rule.target_value.text.clone(),
        })
        .collect()
}

fn schema_model(schema: &Schema) -> SchemaModel {
    SchemaModel {
        enums: schema
            .enums
            .iter()
            .map(|enumeration| EnumModel {
                name: enumeration.name.text.clone(),
                values: enumeration
                    .values
                    .iter()
                    .map(|value| value.text.clone())
                    .collect(),
            })
            .collect(),
        classes: schema
            .classes
            .iter()
            .map(|class| ClassModel {
                name: class.name.text.clone(),
                fields: class
                    .fields
                    .iter()
                    .map(|field| FieldModel {
                        name: field.name.text.clone(),
                        mark: field.mark,
                        type_name: field.ty.text.clone(),
                        pattern: field.pattern.as_ref().map(|pattern| pattern.source.clone()),
                        unhashed: field.unhashed,
                    })
                    .collect(),
            })
            .collect(),
        rules: schema
            .rules
            .iter()
            .map(|rule| RuleModel {
                class: rule.class.text.clone(),
                when_field: rule.when_field.text.clone(),
                value: rule.value.text.clone(),
                then_field: rule.then_field.text.clone(),
                presence: rule.presence,
            })
            .collect(),
        referenced_rules: schema
            .referenced_rules
            .iter()
            .map(|rule| ReferencedRuleModel {
                class: rule.class.text.clone(),
                when_field: rule.when_field.text.clone(),
                value: rule.value.text.clone(),
                other_class: rule.other_class.text.clone(),
                other_field: rule.other_field.text.clone(),
                escape_field: rule.escape_field.as_ref().map(|escape| escape.text.clone()),
            })
            .collect(),
        gate_rules: gate_rule_models(schema),
        summaries: schema
            .summaries
            .iter()
            .map(|summary| SummaryModel {
                class: summary.class.text.clone(),
                by_field: summary.by_field.text.clone(),
            })
            .collect(),
        ranks: schema
            .ranks
            .iter()
            .map(|rank| RankModel {
                class: rank.class.text.clone(),
                by_field: rank.by_field.text.clone(),
                allow: rank.allow.iter().map(|value| value.text.clone()).collect(),
                require: rank.require.iter().map(|value| value.text.clone()).collect(),
            })
            .collect(),
        slot_tables: schema
            .slot_tables
            .iter()
            .map(|table| SlotTableModel {
                class: table.class.text.clone(),
                by_field: table.by_field.text.clone(),
                group: table.group.iter().map(|slot| slot.text.clone()).collect(),
                lines: table
                    .lines
                    .iter()
                    .map(|line| SlotLineModel {
                        value: line.value.text.clone(),
                        spec: match &line.spec {
                            SlotSpec::None => SlotSpecModel::None,
                            SlotSpec::Only(slots) => {
                                SlotSpecModel::Only(slots.iter().map(|slot| slot.text.clone()).collect())
                            }
                            SlotSpec::AtLeast { count, .. } => SlotSpecModel::AtLeast(*count),
                        },
                    })
                    .collect(),
            })
            .collect(),
    }
}
