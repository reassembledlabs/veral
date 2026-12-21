//! The schema: enums, classes with their fields, and rules. A schema file is read by `schema_parser` and checked by
//! `schema_validate`.
use crate::fault::Fault;
use crate::lexer::{Lexed, lex};
use crate::schema_parser::schema;
use crate::schema_validate::validate;
use crate::span::{SourceFile, Span, Word};
use regex::Regex;
use std::collections::BTreeMap;

/// The types a field may have besides an enum or a class.
pub(crate) const BUILT_IN_TYPES: [&str; 2] = ["text", "identifier"];

/// What a pattern looks like, for the `Expected:` line of a fault about one.
pub(crate) const PATTERN_FORM: &str = "/<pattern>/, as in `/R-[0-9]+/`.";

/// The mark after a field name: how many values the field takes.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Mark {
    /// No mark: exactly one.
    One,
    /// `?`: none or one.
    Optional,
    /// `*`: zero or more.
    Many,
    /// `+`: one or more.
    OneOrMore,
}

impl Mark {
    pub(crate) fn is_required(self) -> bool {
        matches!(self, Self::One | Self::OneOrMore)
    }

    pub(crate) fn allows_many(self) -> bool {
        matches!(self, Self::Many | Self::OneOrMore)
    }
}

/// The pattern of an identifier, as the schema wrote it between the slashes, and where. It is only text until the checker
/// (`schema_validate`, rule P1) has found it to be a regular expression.
pub(crate) struct Pattern {
    pub source: String,
    pub span: Span,
}

/// Rule P1 and rule P2 of SPEC.md: the pattern is a regular expression on its own, and stays one inside `^(?:...)$`, which makes
/// it match a whole id and never a part of it. `None` when it is not one. (`R-1)|(x` is no pattern on its own; spliced in
/// without the first check it would be a loose one.)
pub(crate) fn compile_pattern(source: &str) -> Option<Regex> {
    Regex::new(source).ok()?;
    Regex::new(&format!("^(?:{source})$")).ok()
}

pub(crate) struct Field {
    pub name: Word,
    pub mark: Mark,
    pub ty: Word,
    pub pattern: Option<Pattern>,
    /// The field is marked `unhashed`: it is checked and emitted like any field and is left out of the item hash (SPEC.md 12.2).
    pub unhashed: bool,
}

pub(crate) struct Enumeration {
    pub name: Word,
    pub values: Vec<Word>,
}

pub(crate) struct Class {
    pub name: Word,
    pub fields: Vec<Field>,
}

impl Class {
    pub(crate) fn field(&self, name: &str) -> Option<&Field> {
        self.fields.iter().find(|field| field.name.text == name)
    }

    pub(crate) fn id_field(&self) -> Option<&Field> {
        self.field("id")
    }

    pub(crate) fn field_names(&self) -> Vec<&str> {
        self.fields.iter().map(|field| field.name.text.as_str()).collect()
    }
}

/// What a rule asks of its `then` field: that it has a line (`not empty`) or that it has none (`empty`).
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Presence {
    /// `then <field> not empty`: at least one line of the field.
    NotEmpty,
    /// `then <field> empty`: no line of the field.
    Empty,
    /// `then <field> not placeholder`: no line of the field holds the marker `TODO(` (SPEC.md section 6.3). An absent field passes.
    NotPlaceholder,
}

/// The text that makes a value a placeholder: the literal `TODO(`. A configurable marker is a later option (SPEC.md section 6.3).
pub(crate) const PLACEHOLDER_MARKER: &str = "TODO(";

/// The class name of the data blocks that rank outcomes (`rank <Class>`, SPEC.md section 3.2): a block of this class is a rank
/// block, not an item, unless the schema declares a class of this name.
pub(crate) const RANK_BLOCK: &str = "rank";

/// `rule <Class>: if <when_field> = <value> then every <ref_field> has <target_field> = <target_value>`: when the condition holds,
/// each instance that `ref_field` names has `target_field` equal to `target_value`.
pub(crate) struct GateRule {
    pub class: Word,
    pub when_field: Word,
    pub value: Word,
    pub ref_field: Word,
    pub target_field: Word,
    pub target_value: Word,
    /// The rule as written after the colon, to show in a message.
    pub text: String,
    pub line: usize,
}

/// `summary <class> by <by_field>`: the pass message counts the instances of the class for each value of the enum field.
pub(crate) struct Summary {
    pub class: Word,
    pub by_field: Word,
}

/// `rank <class> by <by_field>: allow <values>, require <values>`: which instances may be, and which must be, in a tier of the
/// `rank <class>` data block, by the value of the enum field.
pub(crate) struct RankDecl {
    pub class: Word,
    pub by_field: Word,
    pub allow: Vec<Word>,
    pub require: Vec<Word>,
    /// The line of the declaration.
    pub line: usize,
}

/// `rule <Class>: if <when_field> = <value> then <then_field> (not empty | empty)`
pub(crate) struct Rule {
    pub class: Word,
    pub when_field: Word,
    pub value: Word,
    pub then_field: Word,
    pub presence: Presence,
    /// The rule as written after the colon, to show in a message.
    pub text: String,
    pub line: usize,
}

/// `rule <Class>: if <when_field> = <value> then referenced by <other_class>.<other_field> or <escape_field> not empty`: when the
/// condition holds, some instance of `other_class` names this one in its `other_field`, or this one has a line of `escape_field`.
pub(crate) struct ReferencedRule {
    pub class: Word,
    pub when_field: Word,
    pub value: Word,
    pub other_class: Word,
    pub other_field: Word,
    /// `None`: the rule has no `or` part, and only an instance of the other class excuses it.
    pub escape_field: Option<Word>,
    /// The rule as written after the colon, to show in a message.
    pub text: String,
    pub line: usize,
}

/// What a line of a slot table asks of the slot group.
pub(crate) enum SlotSpec {
    /// `none`: no slot has a line.
    None,
    /// The listed slots have a line and the rest of the group has none.
    Only(Vec<Word>),
    /// `at least <count>`: at least that many slots of the group have a line.
    AtLeast { count: usize, span: Span },
}

/// One line of a slot table: for the enum value, which slots the instance uses.
pub(crate) struct SlotLine {
    pub value: Word,
    pub spec: SlotSpec,
    /// The line as written (without its indent), to show in a message.
    pub text: String,
    pub line: usize,
}

/// `slots <class> by <by_field>: <group>` and its lines: for each value of the enum `by_field`, the slots of the group that an
/// instance of the class has lines for.
pub(crate) struct SlotTable {
    pub class: Word,
    pub by_field: Word,
    pub group: Vec<Word>,
    pub lines: Vec<SlotLine>,
    /// The header line of the table.
    pub header: Span,
}

#[derive(Default)]
pub(crate) struct Schema {
    pub enums: Vec<Enumeration>,
    pub classes: Vec<Class>,
    pub rules: Vec<Rule>,
    pub referenced_rules: Vec<ReferencedRule>,
    pub slot_tables: Vec<SlotTable>,
    pub gate_rules: Vec<GateRule>,
    pub summaries: Vec<Summary>,
    pub ranks: Vec<RankDecl>,
    /// The compiled pattern of each class that has one, by class name. Filled by `load`, once every pattern has been found to
    /// be a regular expression; empty for a schema that was only parsed.
    pub id_regexes: BTreeMap<String, Regex>,
}

/// What a type name stands for.
pub(crate) enum TypeKind<'a> {
    Text,
    Identifier,
    Enum(&'a Enumeration),
    Class(&'a Class),
}

impl Schema {
    pub(crate) fn class(&self, name: &str) -> Option<&Class> {
        self.classes.iter().find(|class| class.name.text == name)
    }

    /// Whether a block of this class is a rank block (`rank <Class>`) and not an item.
    pub(crate) fn is_rank_block(&self, class: &str) -> bool {
        class == RANK_BLOCK && self.class(class).is_none()
    }

    /// The rank declaration of a class.
    pub(crate) fn rank_of(&self, class: &str) -> Option<&RankDecl> {
        self.ranks.iter().find(|rank| rank.class.text == class)
    }

    /// The enum that a field of a class is typed with.
    pub(crate) fn enum_of(&self, class: &Class, field: &str) -> Option<&Enumeration> {
        match self.kind_of(&class.field(field)?.ty.text)? {
            TypeKind::Enum(enumeration) => Some(enumeration),
            _ => None,
        }
    }

    pub(crate) fn kind_of(&self, type_name: &str) -> Option<TypeKind<'_>> {
        match type_name {
            "text" => Some(TypeKind::Text),
            "identifier" => Some(TypeKind::Identifier),
            _ => self
                .enums
                .iter()
                .find(|e| e.name.text == type_name)
                .map(TypeKind::Enum)
                .or_else(|| self.class(type_name).map(TypeKind::Class)),
        }
    }
}

/// Reads the schema file: the syntax only. The faults are the parser's (the first syntax fault) and the lexer's (where it
/// stopped), the parser's first because it is earlier in the file; the lexer's fault is always reported.
pub(crate) fn read(file: usize, source: &SourceFile) -> Result<Schema, Vec<Fault>> {
    let Lexed { lines, fault, .. } = lex(file, source);
    match (schema(file, &lines), fault) {
        (Ok(schema), None) => Ok(schema),
        (Ok(_), Some(lexer_fault)) => Err(vec![lexer_fault]),
        (Err(parser_fault), Some(lexer_fault)) => Err(vec![parser_fault, lexer_fault]),
        (Err(parser_fault), None) => Err(vec![parser_fault]),
    }
}

/// Reads and checks the schema file. The faults of a schema are all listed; the data is not checked against a faulty schema.
pub(crate) fn load(file: usize, source: &SourceFile) -> Result<Schema, Vec<Fault>> {
    let mut schema = read(file, source)?;
    let faults = validate(file, &schema);
    if !faults.is_empty() {
        return Err(faults);
    }
    // every pattern is a regular expression now (rule P1), so each compiles
    let regexes: BTreeMap<String, Regex> = schema
        .classes
        .iter()
        .filter_map(|class| {
            let pattern = class.id_field()?.pattern.as_ref()?;
            Some((class.name.text.clone(), compile_pattern(&pattern.source)?))
        })
        .collect();
    schema.id_regexes = regexes;
    Ok(schema)
}
