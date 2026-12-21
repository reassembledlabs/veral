//! The parser of a schema file (SPEC.md section 3.1), one function for each production, named after it and quoting it. It stops
//! at the first syntax fault. The two kinds of line a schema has (0 or 4 leading spaces) are read through a [`Cursor`].
use crate::fault::Fault;
use crate::lexer::{Cursor, Line, LineKind, is_name, split_word};
use crate::schema::{
    Class, Enumeration, Field, GateRule, Mark, PATTERN_FORM, Pattern, Presence, RankDecl, ReferencedRule,
    Rule, Schema, SlotLine, SlotSpec, SlotTable, Summary,
};
use crate::span::{Span, Word};
use crate::suggest::did_you_mean;

/// The forms of a rule that the language reads.
const RULE_FORM: &str = "rule <Class>: if <field> = <value> then <field> not empty (or: then <field> empty, or: then <field> not placeholder, or: then referenced by <Class>.<field> [or <field> not empty], or: then every <field> has <field> = <value>)";

/// The form of a slots line, for the `Expected:` line of a fault about one.
const SLOTS_FORM: &str = "slots <Class> by <field>: <slot> | <slot>";

/// The form of a summary line.
const SUMMARY_FORM: &str = "summary <Class> by <field>";

/// The form of a rank line.
const RANK_FORM: &str = "rank <Class> by <field>: allow <value> <value>, require <value>";

/// One word of what follows the colon of a rule.
enum RuleWord {
    /// This word exactly.
    Literal(&'static str),
    /// A field name (a `Name`).
    Field,
    /// Any word.
    Value,
    /// A class and a field of it, `Class.field`.
    Target,
}

/// A rule as read: one of its three kinds.
enum AnyRule {
    Plain(Rule),
    Referenced(ReferencedRule),
    Gate(GateRule),
}

/// How the words of a rule end: what the `then` field must be, the referenced-by form or the gate.
enum Ending {
    Presence(Presence),
    Referenced,
    Gate,
}

/// The words after `then referenced`: `by` and the class and field.
const REFERENCED_TAIL: [RuleWord; 2] = [RuleWord::Literal("by"), RuleWord::Target];

/// The optional words after the class and field of a referenced-by rule: `or`, a field and `not empty`.
const REFERENCED_ESCAPE: [RuleWord; 4] = [
    RuleWord::Literal("or"),
    RuleWord::Field,
    RuleWord::Literal("not"),
    RuleWord::Literal("empty"),
];

/// The words after `then every`: a field, `has`, a field, `=` and a value.
const GATE_TAIL: [RuleWord; 5] = [
    RuleWord::Field,
    RuleWord::Literal("has"),
    RuleWord::Field,
    RuleWord::Literal("="),
    RuleWord::Value,
];

/// The first six words of what follows the colon of a rule, in order. The words after them are `not empty` or `empty`.
const RULE_HEAD: [RuleWord; 6] = [
    RuleWord::Literal("if"),
    RuleWord::Field,
    RuleWord::Literal("="),
    RuleWord::Value,
    RuleWord::Literal("then"),
    RuleWord::Field,
];

/// `Schema ::= Declaration*`
pub(crate) fn schema(file: usize, lines: &[Line]) -> Result<Schema, Fault> {
    let mut cursor = Cursor::new(lines);
    let mut schema = Schema::default();
    while let Some(line) = cursor.peek() {
        match line.kind {
            LineKind::Head => {
                cursor.next_line();
                declaration(file, line, &mut cursor, &mut schema)?;
            }
            LineKind::Field => {
                return Err(Fault::syntax(
                    file,
                    line.span(),
                    "A field line belongs under a class line.",
                    "`class <Name>` on the line above.",
                ));
            }
            LineKind::Continuation => return Err(no_continuation(file, line)),
        }
    }
    Ok(schema)
}

fn no_continuation(file: usize, line: &Line) -> Fault {
    Fault::syntax(
        file,
        line.span(),
        "A line of 8 spaces continues a value, and a schema has no values to continue.",
        "0 spaces for a declaration, 4 for a field line under a class line.",
    )
}

/// `Declaration ::= EnumDecl | ClassDecl | RuleDecl | ReferencedRuleDecl | GateRuleDecl | SlotsDecl | SummaryDecl | RankDecl`
fn declaration(file: usize, line: &Line, cursor: &mut Cursor, schema: &mut Schema) -> Result<(), Fault> {
    let (keyword, rest) = split_word(&line.text);
    match keyword {
        "enum" => schema.enums.push(enum_decl(file, line, rest)?),
        "class" => schema.classes.push(class_decl(file, line, rest, cursor)?),
        "rule" => match rule_decl(file, line, rest)? {
            AnyRule::Plain(rule) => schema.rules.push(rule),
            AnyRule::Referenced(rule) => schema.referenced_rules.push(rule),
            AnyRule::Gate(rule) => schema.gate_rules.push(rule),
        },
        "slots" => schema.slot_tables.push(slots_decl(file, line, rest, cursor)?),
        "summary" => schema.summaries.push(summary_decl(file, line, rest)?),
        "rank" => schema.ranks.push(rank_decl(file, line, rest)?),
        _ => return Err(unknown_keyword(file, line, keyword)),
    }
    Ok(())
}

fn unknown_keyword(file: usize, line: &Line, keyword: &str) -> Fault {
    let sentence =
        format!("`{keyword}` does not start an enum, a class, a rule, a slots table, a summary or a rank.");
    Fault::syntax(
        file,
        line.span_of_start(keyword.chars().count()),
        sentence,
        "enum, class, rule, slots, summary or rank at the start of the line.",
    )
    .maybe_note(did_you_mean(
        keyword,
        &["enum", "class", "rule", "slots", "summary", "rank"],
    ))
}

/// `SummaryDecl ::= 'summary' S+ Name S+ 'by' S+ Name NEWLINE`
fn summary_decl(file: usize, line: &Line, rest: &str) -> Result<Summary, Fault> {
    let words = words_from(line, line.col_of_suffix(rest), rest);
    let [class, by, by_field] = &words[..] else {
        return Err(Fault::syntax(
            file,
            line.span_of_suffix(rest),
            "A summary line needs a class, `by` and a field.",
            SUMMARY_FORM,
        ));
    };
    check_class_by_field(file, [class, by, by_field], ("summary", SUMMARY_FORM))?;
    Ok(Summary {
        class: class.clone(),
        by_field: by_field.clone(),
    })
}

/// The three words `<Class> by <field>` of a summary or a rank line: a name, `by` and a name. `what` is the noun of the line and
/// its form, for the fault.
fn check_class_by_field(
    file: usize,
    [class, by, by_field]: [&Word; 3],
    what: (&str, &str),
) -> Result<(), Fault> {
    for (word, ok) in [
        (class, is_name(&class.text)),
        (by, by.text == "by"),
        (by_field, is_name(&by_field.text)),
    ] {
        if !ok {
            let sentence = format!("`{}` is not what a {} line has here.", word.text, what.0);
            return Err(Fault::syntax(file, word.span, sentence, what.1));
        }
    }
    Ok(())
}

/// `RankDecl ::= 'rank' S+ Name S+ 'by' S+ Name S* ':' S* 'allow' ( S+ EnumValue )+ ( S* ',' S* 'require' ( S+ EnumValue )+ )? NEWLINE`
fn rank_decl(file: usize, line: &Line, rest: &str) -> Result<RankDecl, Fault> {
    let Some((head, tail)) = rest.split_once(':') else {
        return Err(Fault::syntax(
            file,
            line.span_of_suffix(rest),
            "A rank line needs a class, `by` and a field, a colon and `allow` values.",
            RANK_FORM,
        ));
    };
    let base = line.col_of_suffix(rest);
    let words = words_from(line, base, head);
    let [class, by, by_field] = &words[0..] else {
        return Err(Fault::syntax(
            file,
            line.span_of_suffix(rest),
            "A rank line needs a class, `by` and a field before the colon.",
            RANK_FORM,
        ));
    };
    check_class_by_field(file, [class, by, by_field], ("rank", RANK_FORM))?;
    let pieces: Vec<&str> = tail.split(',').collect();
    let tail_col = base + head.chars().count() + 1;
    let [allow_text, rest_pieces @ ..] = pieces.as_slice() else {
        return Err(Fault::syntax(
            file,
            line.span_after(),
            "A rank line needs `allow` values.",
            RANK_FORM,
        ));
    };
    let allow = rank_values(file, line, tail_col, allow_text, "allow")?;
    let require = match rest_pieces {
        [] => Vec::new(),
        [require_text] => rank_values(
            file,
            line,
            tail_col + allow_text.chars().count() + 1,
            require_text,
            "require",
        )?,
        _ => {
            return Err(Fault::syntax(
                file,
                line.span_of_suffix(tail),
                "A rank line has `allow` and, after one comma, `require`.",
                RANK_FORM,
            ));
        }
    };
    Ok(RankDecl {
        class: class.clone(),
        by_field: by_field.clone(),
        allow,
        require,
        line: line.number,
    })
}

/// The words of one part of a rank line, which start with `keyword` and are followed by at least one enum value.
fn rank_values(file: usize, line: &Line, col: usize, piece: &str, keyword: &str) -> Result<Vec<Word>, Fault> {
    let words = words_from(line, col, piece);
    let Some((first, values)) = words.split_first() else {
        return Err(Fault::syntax(
            file,
            line.span_after(),
            format!("A rank line needs at least one value after `{keyword}`."),
            RANK_FORM,
        ));
    };
    if first.text != keyword {
        return Err(Fault::syntax(
            file,
            first.span,
            format!("`{}` is not what a rank line has here.", first.text),
            RANK_FORM,
        ));
    }
    if values.is_empty() {
        return Err(Fault::syntax(
            file,
            first.span,
            format!("A rank line needs at least one value after `{keyword}`."),
            RANK_FORM,
        ));
    }
    values
        .iter()
        .map(|value| enum_value(file, &value.text, value.span, RANK_FORM))
        .collect()
}

/// `SlotsDecl ::= 'slots' S+ Name S+ 'by' S+ Name S* ':' S* ( Name - ( 'none' | 'at' ) ) ( S* '|' S* ( Name - ( 'none' | 'at' ) ) )* NEWLINE ( Indent SlotLine )*`
fn slots_decl(file: usize, line: &Line, rest: &str, cursor: &mut Cursor) -> Result<SlotTable, Fault> {
    let Some((head, group)) = rest.split_once(':') else {
        return Err(Fault::syntax(
            file,
            line.span_of_suffix(rest),
            "A slots line needs a class, `by` and a field, a colon and its slots.",
            SLOTS_FORM,
        ));
    };
    let base = line.col_of_suffix(rest);
    let words = words_from(line, base, head);
    let [class, by, by_field] = words.as_slice() else {
        return Err(Fault::syntax(
            file,
            line.span_of_suffix(rest),
            "A slots line needs a class, `by` and a field before the colon.",
            SLOTS_FORM,
        ));
    };
    let not_here = |word: &Word| {
        Fault::syntax(
            file,
            word.span,
            format!("`{}` is not what a slots line has here.", word.text),
            SLOTS_FORM,
        )
    };
    if !is_name(&class.text) {
        return Err(not_here(class));
    }
    if by.text != "by" || !is_name(&by_field.text) {
        return Err(not_here(if by.text == "by" { by_field } else { by }));
    }
    let mut table = SlotTable {
        class: class.clone(),
        by_field: by_field.clone(),
        group: slot_group(file, line, base + head.chars().count() + 1, group)?,
        lines: Vec::new(),
        header: line.span(),
    };
    while let Some(next) = cursor.peek() {
        match next.kind {
            LineKind::Head => break,
            LineKind::Field => {
                cursor.next_line();
                table.lines.push(slot_line(file, next)?);
            }
            LineKind::Continuation => return Err(no_continuation(file, next)), // under a slots table
        }
    }
    Ok(table)
}

/// The slots after the colon of a slots line, separated by `|`. `none` and `at` are the words a slot line starts with, so they
/// cannot name a slot.
fn slot_group(file: usize, line: &Line, start: usize, group: &str) -> Result<Vec<Word>, Fault> {
    let mut offset = start;
    let mut slots = Vec::new();
    for piece in group.split('|') {
        let lead = piece.chars().take_while(|c| *c == ' ').count();
        let text = piece.trim_matches(' ');
        let span = line.span_at(offset + lead, text.chars().count().max(1));
        let sentence = if text.is_empty() {
            Some("A slot name is missing here.".to_string())
        } else if !is_name(text) {
            Some(format!("`{text}` is not a slot name."))
        } else if text == "none" || text == "at" {
            Some(format!(
                "`{text}` cannot be a slot name: a slot line starts with it."
            ))
        } else {
            None
        };
        if let Some(sentence) = sentence {
            return Err(Fault::syntax(file, span, sentence, SLOTS_FORM));
        }
        slots.push(Word {
            text: text.to_string(),
            span,
        });
        offset += piece.chars().count() + 1;
    }
    Ok(slots)
}

/// `SlotLine ::= EnumValue S+ ( 'none' | 'at' S+ 'least' S+ Digit+ | ( Name - ( 'none' | 'at' ) ) ( S+ ( Name - ( 'none' | 'at' ) ) )* ) NEWLINE`
fn slot_line(file: usize, line: &Line) -> Result<SlotLine, Fault> {
    let (value_text, spec_text) = split_word(&line.text);
    let value_span = line.span_of_start(value_text.chars().count().max(1));
    let value = enum_value(
        file,
        value_text,
        value_span,
        "<value> <slots>, as in `event  when`.",
    )?;
    if spec_text.is_empty() {
        return Err(Fault::syntax(
            file,
            line.span_after(),
            format!("The slot line for `{value_text}` needs `none`, slots or `at least <n>`."),
            "none, or the slots it uses, or at least <n>.",
        ));
    }
    let words = words_from(line, line.col_of_suffix(spec_text), spec_text);
    let spec = match words.as_slice() {
        [only] if only.text == "none" => SlotSpec::None,
        [first, extra, ..] if first.text == "none" => {
            return Err(Fault::syntax(
                file,
                extra.span,
                "`none` stands alone on a slot line.",
                "none, with no slot after it.",
            ));
        }
        [first, ..] if first.text == "at" => at_least(file, line, spec_text, &words)?,
        slots => {
            if let Some(bad) = slots.iter().find(|word| !is_slot_name(&word.text)) {
                return Err(Fault::syntax(
                    file,
                    bad.span,
                    format!("`{}` is not a slot name.", bad.text),
                    "slot names, separated by spaces.",
                ));
            }
            SlotSpec::Only(slots.to_vec())
        }
    };
    Ok(SlotLine {
        value,
        spec,
        text: line.text.clone(),
        line: line.number,
    })
}

/// A slot name: a name that is not `none` or `at`, which start the other two kinds of slot line.
fn is_slot_name(text: &str) -> bool {
    is_name(text) && text != "none" && text != "at"
}

/// `at least <n>`: the three words, the last all digits.
fn at_least(file: usize, line: &Line, spec_text: &str, words: &[Word]) -> Result<SlotSpec, Fault> {
    if let [at, least, number] = words
        && at.text == "at"
        && least.text == "least"
        && number.text.chars().all(|c| c.is_ascii_digit())
    {
        // a number too large for `usize` stays the largest one, so the range check says it is out of range
        let count = number.text.parse::<usize>().unwrap_or(usize::MAX);
        return Ok(SlotSpec::AtLeast {
            count,
            span: number.span,
        });
    }
    Err(Fault::syntax(
        file,
        line.span_of_suffix(spec_text),
        "`at least` is written `at least <n>`, with a whole number.",
        "at least 2",
    ))
}

/// `EnumDecl ::= 'enum' S+ Name S* ':' S* EnumValue ( S* '|' S* EnumValue )* NEWLINE`
fn enum_decl(file: usize, line: &Line, rest: &str) -> Result<Enumeration, Fault> {
    const FORM: &str = "enum <Name>: <value> | <value>";
    let Some((name, values)) = rest.split_once(':') else {
        return Err(Fault::syntax(
            file,
            line.span_of_suffix(rest),
            "An enum line needs a name, a colon and its values.",
            FORM,
        ));
    };
    let name = name.trim_matches(' ');
    let name_span = line.span_at(line.col_of_suffix(rest), name.chars().count());
    if !is_name(name) {
        return Err(Fault::syntax(
            file,
            name_span,
            format!("`{name}` is not a name for an enum."),
            FORM,
        ));
    }
    let mut offset = line.col_of_suffix(values);
    let mut words = Vec::new();
    for piece in values.split('|') {
        let lead = piece.chars().take_while(|c| *c == ' ').count();
        let text = piece.trim_matches(' ');
        let span = line.span_at(offset + lead, text.chars().count().max(1));
        words.push(enum_value(file, text, span, FORM)?);
        offset += piece.chars().count() + 1;
    }
    Ok(Enumeration {
        name: Word {
            text: name.to_string(),
            span: name_span,
        },
        values: words,
    })
}

/// `EnumValue ::= ValueChar+`
fn enum_value(file: usize, text: &str, span: Span, form: &str) -> Result<Word, Fault> {
    if text.is_empty() {
        return Err(Fault::syntax(
            file,
            span,
            "A value of the enum is missing here.",
            form,
        ));
    }
    if !text
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        let sentence = format!("`{text}` is not a value an enum can hold.");
        return Err(Fault::syntax(
            file,
            span,
            sentence,
            "values of letters, digits, `_` and `-`.",
        ));
    }
    Ok(Word {
        text: text.to_string(),
        span,
    })
}

/// `ClassDecl ::= 'class' S+ Name NEWLINE ( Indent FieldDecl )*`
fn class_decl(file: usize, line: &Line, rest: &str, cursor: &mut Cursor) -> Result<Class, Fault> {
    if !is_name(rest) {
        return Err(Fault::syntax(
            file,
            line.span_of_suffix(rest),
            "A class line is `class` and a name.",
            "class <Name>",
        ));
    }
    let mut class = Class {
        name: Word {
            text: rest.to_string(),
            span: line.span_of_suffix(rest),
        },
        fields: Vec::new(),
    };
    while let Some(next) = cursor.peek() {
        match next.kind {
            LineKind::Head => break,
            LineKind::Field => {
                cursor.next_line();
                class.fields.push(field_decl(file, next)?);
            }
            LineKind::Continuation => return Err(no_continuation(file, next)),
        }
    }
    Ok(class)
}

/// `FieldDecl ::= IdField | OtherField`
fn field_decl(file: usize, line: &Line) -> Result<Field, Fault> {
    let (first, rest) = split_word(&line.text);
    let (name, mark) = mark(file, line, first)?;
    if !is_name(name) {
        return Err(Fault::syntax(
            file,
            line.span_of_start(name.chars().count()),
            format!("`{first}` is not a field name."),
            "a name of letters, digits and `_`, then a mark `?`, `*` or `+` or none.",
        ));
    }
    if name == "id" {
        id_field(file, line, mark, rest)
    } else {
        other_field(file, line, (name, mark), rest)
    }
}

/// `Mark ::= '?' | '*' | '+'`: the mark at the end of a field's first word, and the name before it. No mark means exactly one.
fn mark<'a>(file: usize, line: &Line, word: &'a str) -> Result<(&'a str, Mark), Fault> {
    for (suffix, mark) in [('?', Mark::Optional), ('*', Mark::Many), ('+', Mark::OneOrMore)] {
        if let Some(name) = word.strip_suffix(suffix) {
            if name.ends_with(['?', '*', '+']) {
                return Err(Fault::syntax(
                    file,
                    line.span_at(line.col + name.chars().count() - 1, 2),
                    "A field has one mark at most.",
                    "one of `?`, `*` or `+` after the name, or none.",
                ));
            }
            return Ok((name, mark));
        }
    }
    Ok((word, Mark::One))
}

/// `IdField ::= 'id' S+ 'identifier' ( S+ Pattern )? NEWLINE`
fn id_field(file: usize, line: &Line, mark: Mark, rest: &str) -> Result<Field, Fault> {
    let name_span = line.span_of_start(2);
    if mark != Mark::One {
        return Err(Fault::syntax(
            file,
            name_span,
            "The field `id` is exactly one and takes no mark.",
            "id  identifier",
        ));
    }
    let (type_name, tail) = split_word(rest);
    let type_span = line.span_at(line.col_of_suffix(rest), type_name.chars().count().max(1));
    if !is_name(type_name) {
        return Err(needs_a_type(file, "id", type_span));
    }
    if type_name != "identifier" {
        return Err(Fault::syntax(
            file,
            type_span,
            "The field `id` has the type `identifier`.",
            "id  identifier",
        ));
    }
    if tail == UNHASHED {
        return Err(Fault::syntax(
            file,
            line.span_of_suffix(tail),
            "The field `id` is always in the hash and takes no `unhashed`.",
            "id  identifier",
        ));
    }
    let pattern = if tail.is_empty() {
        None
    } else {
        Some(pattern(file, line, tail)?)
    };
    Ok(Field {
        name: Word {
            text: "id".to_string(),
            span: name_span,
        },
        mark,
        ty: Word {
            text: type_name.to_string(),
            span: type_span,
        },
        pattern,
        unhashed: false,
    })
}

/// The word that marks a field as left out of the item hash.
const UNHASHED: &str = "unhashed";

/// `Unhashed ::= 'unhashed'`
///
/// The tail of an `OtherField` after its type: `Ok(true)` for the word once, `Ok(false)` for nothing. A second `unhashed` and any
/// other word after it are `syntax` errors.
fn unhashed(file: usize, line: &Line, tail: &str) -> Result<bool, Fault> {
    let (word, after) = split_word(tail);
    if word != UNHASHED {
        return Ok(false);
    }
    if after.is_empty() {
        return Ok(true);
    }
    let sentence = if split_word(after).0 == UNHASHED {
        "`unhashed` is written once at most."
    } else {
        "Nothing may follow `unhashed`."
    };
    Err(Fault::syntax(
        file,
        line.span_of_suffix(after),
        sentence,
        "nothing after `unhashed`.",
    ))
}

/// `OtherField ::= ( Name - 'id' ) Mark? S+ TypeName ( S+ Unhashed )? NEWLINE`
fn other_field(file: usize, line: &Line, (name, mark): (&str, Mark), rest: &str) -> Result<Field, Fault> {
    let name_span = line.span_of_start(name.chars().count());
    let (type_word, tail) = split_word(rest);
    let type_span = line.span_at(line.col_of_suffix(rest), type_word.chars().count().max(1));
    let ty = type_name(file, name, type_word, type_span)?;
    let unhashed = unhashed(file, line, tail)?;
    if !tail.is_empty() && !unhashed {
        let sentence = if tail.starts_with('/') {
            "Only the type `identifier` takes a pattern."
        } else {
            "Nothing may follow the type of a field."
        };
        return Err(Fault::syntax(
            file,
            line.span_of_suffix(tail),
            sentence,
            "nothing after the type.",
        ));
    }
    Ok(Field {
        name: Word {
            text: name.to_string(),
            span: name_span,
        },
        mark,
        ty,
        pattern: None,
        unhashed,
    })
}

/// `TypeName ::= Name - 'identifier'`
fn type_name(file: usize, field: &str, word: &str, span: Span) -> Result<Word, Fault> {
    if !is_name(word) {
        return Err(needs_a_type(file, field, span));
    }
    if word == "identifier" {
        return Err(Fault::syntax(
            file,
            span,
            "The type `identifier` is only for the field `id`.",
            "text, an enum or a class.",
        ));
    }
    Ok(Word {
        text: word.to_string(),
        span,
    })
}

fn needs_a_type(file: usize, field: &str, span: Span) -> Fault {
    Fault::syntax(
        file,
        span,
        format!("The field `{field}` needs a type."),
        "<name><mark> <type>, as in `broader?  Term`.",
    )
}

/// `Pattern ::= '/' Char+ '/'`
///
/// It is the last element of `IdField`, so it is the rest of the line: it starts with `/` and the last character of the line
/// closes it. Whether it is a regular expression is rule P1, which the checker applies (`schema_validate`), not this parser.
fn pattern(file: usize, line: &Line, tail: &str) -> Result<Pattern, Fault> {
    let span = line.span_of_suffix(tail);
    let Some(source) = tail
        .strip_prefix('/')
        .and_then(|inner| inner.strip_suffix('/'))
        .filter(|inner| !inner.is_empty())
    else {
        return Err(Fault::syntax(
            file,
            span,
            "A pattern is written between slashes.",
            PATTERN_FORM,
        ));
    };
    Ok(Pattern {
        source: source.to_string(),
        span,
    })
}

/// `RuleDecl ::= 'rule' S+ Name S* ':' S* 'if' S+ Name S+ '=' S+ Word S+ 'then' S+ Name S+ ( 'not' S+ ( 'empty' | 'placeholder' ) | 'empty' ) NEWLINE`
///
/// The rule is read by position: the words are the same whatever the fields are called, so a field may be named `if`, `then`,
/// `not` or `empty` (SPEC.md section 3.1, the paragraph after the grammar).
fn rule_decl(file: usize, line: &Line, rest: &str) -> Result<AnyRule, Fault> {
    let Some((class, body)) = rest.split_once(':') else {
        return Err(Fault::syntax(
            file,
            line.span_of_suffix(rest),
            "A rule needs a class name and a colon.",
            RULE_FORM,
        ));
    };
    let class = class.trim_matches(' ');
    let class_span = line.span_at(line.col_of_suffix(rest), class.chars().count());
    if !is_name(class) {
        return Err(Fault::syntax(
            file,
            class_span,
            format!("`{class}` is not a class name."),
            RULE_FORM,
        ));
    }
    let body = body.trim_start_matches(' ');
    let words = words_from(line, line.col_of_suffix(body), body);
    let ending = check_body(file, line, &words)?;
    let class = Word {
        text: class.to_string(),
        span: class_span,
    };
    let text = body.to_string();
    let number = line.number;
    Ok(match (ending, words.as_slice()) {
        (Ending::Presence(presence), [_, when_field, _, value, _, then_field, ..]) => AnyRule::Plain(Rule {
            class,
            when_field: when_field.clone(),
            value: value.clone(),
            then_field: then_field.clone(),
            presence,
            text,
            line: number,
        }),
        (Ending::Referenced, words) => AnyRule::Referenced(
            referenced_rule_decl(class, words, text, number).ok_or_else(|| too_soon(file, line))?,
        ),
        (Ending::Gate, words) => {
            AnyRule::Gate(gate_rule_decl(class, words, text, number).ok_or_else(|| too_soon(file, line))?)
        }
        // `check_body` has seen every word the rule needs
        _ => return Err(too_soon(file, line)),
    })
}

/// `ReferencedRuleDecl ::= 'rule' S+ Name S* ':' S* 'if' S+ Name S+ '=' S+ Word S+ 'then' S+ 'referenced' S+ 'by' S+ Name '.' Name ( S+ 'or' S+ Name S+ 'not' S+ 'empty' )? NEWLINE`
///
/// The words have been checked by `check_body`; this reads the rule's parts out of them, `None` if a word is missing.
fn referenced_rule_decl(class: Word, words: &[Word], text: String, line: usize) -> Option<ReferencedRule> {
    let [_, when_field, _, value, _, _, _, target, rest @ ..] = words else {
        return None;
    };
    let (other_class, other_field) = split_target(target);
    Some(ReferencedRule {
        class,
        when_field: when_field.clone(),
        value: value.clone(),
        other_class,
        other_field,
        escape_field: rest.get(1).cloned(),
        text,
        line,
    })
}

/// `GateRuleDecl ::= 'rule' S+ Name S* ':' S* 'if' S+ Name S+ '=' S+ Word S+ 'then' S+ 'every' S+ Name S+ 'has' S+ Name S+ '=' S+ Word NEWLINE`
///
/// The words have been checked by `check_body`; this reads the rule's parts out of them, `None` if a word is missing.
fn gate_rule_decl(class: Word, words: &[Word], text: String, line: usize) -> Option<GateRule> {
    let [
        _,
        when_field,
        _,
        value,
        _,
        _,
        ref_field,
        _,
        target_field,
        _,
        target_value,
        ..,
    ] = words
    else {
        return None;
    };
    Some(GateRule {
        class,
        when_field: when_field.clone(),
        value: value.clone(),
        ref_field: ref_field.clone(),
        target_field: target_field.clone(),
        target_value: target_value.clone(),
        text,
        line,
    })
}

fn too_soon(file: usize, line: &Line) -> Fault {
    Fault::syntax(file, line.span_after(), "The rule ends too soon.", RULE_FORM)
}

/// `Class.field` as the two words it is made of, each with its place. The word has been checked to be one (`is_target`).
fn split_target(target: &Word) -> (Word, Word) {
    let (class, field) = target.text.split_once('.').unwrap_or((&target.text, ""));
    let class_len = class.chars().count();
    (
        Word {
            text: class.to_string(),
            span: Span {
                len: class_len,
                ..target.span
            },
        },
        Word {
            text: field.to_string(),
            span: Span {
                col: target.span.col + class_len + 1,
                len: field.chars().count(),
                ..target.span
            },
        },
    )
}

/// Whether the word is `Class.field`: two names with a dot between them.
fn is_target(word: &str) -> bool {
    word.split_once('.')
        .is_some_and(|(class, field)| is_name(class) && is_name(field))
}

/// The words of `from`, a piece of the line's text that starts at column `base`, each with its place.
fn words_from(line: &Line, base: usize, from: &str) -> Vec<Word> {
    let mut offset = 0;
    let mut words = Vec::new();
    for piece in from.split(' ') {
        let len = piece.chars().count();
        if len > 0 {
            words.push(Word {
                text: piece.to_string(),
                span: line.span_at(base + offset, len),
            });
        }
        offset += len + 1;
    }
    words
}

/// The words of a rule against its form: the six of `RULE_HEAD`, then `not empty` or `empty`, then nothing. What the rule asks
/// of the `then` field is told by the seventh word.
///
/// A seventh word `by`, after the sixth word `referenced`, starts the referenced-by form instead (`REFERENCED_TAIL`).
fn check_body(file: usize, line: &Line, words: &[Word]) -> Result<Ending, Fault> {
    expect_words(file, line, words, 0, &RULE_HEAD)?;
    let Some(seventh) = words.get(RULE_HEAD.len()) else {
        return Err(too_soon(file, line));
    };
    let sixth = words
        .get(RULE_HEAD.len() - 1)
        .map_or("", |sixth| sixth.text.as_str());
    // the gate is told by `every` and, two words later, `has`: a field may still be called `every`
    let gate = sixth == "every"
        && words
            .get(RULE_HEAD.len() + 1)
            .is_some_and(|word| word.text == "has");
    let (ending, ending_words, count) = match seventh.text.as_str() {
        _ if gate => {
            expect_words(file, line, words, RULE_HEAD.len(), &GATE_TAIL)?;
            (Ending::Gate, "the value", RULE_HEAD.len() + GATE_TAIL.len())
        }
        "empty" => (Ending::Presence(Presence::Empty), "empty", RULE_HEAD.len() + 1),
        "not" => match words.get(RULE_HEAD.len() + 1) {
            Some(word) if word.text == "placeholder" => (
                Ending::Presence(Presence::NotPlaceholder),
                "not placeholder",
                RULE_HEAD.len() + 2,
            ),
            _ => {
                expect_words(
                    file,
                    line,
                    words,
                    RULE_HEAD.len() + 1,
                    &[RuleWord::Literal("empty")],
                )?;
                (
                    Ending::Presence(Presence::NotEmpty),
                    "not empty",
                    RULE_HEAD.len() + 2,
                )
            }
        },
        "by" if sixth == "referenced" => {
            expect_words(file, line, words, RULE_HEAD.len(), &REFERENCED_TAIL)?;
            let plain = RULE_HEAD.len() + REFERENCED_TAIL.len();
            if words.len() > plain {
                expect_words(file, line, words, plain, &REFERENCED_ESCAPE)?;
                (Ending::Referenced, "not empty", plain + REFERENCED_ESCAPE.len())
            } else {
                (Ending::Referenced, "the field", plain)
            }
        }
        _ => return Err(not_here(file, seventh)),
    };
    match words.get(count) {
        Some(extra) => Err(Fault::syntax(
            file,
            extra.span,
            format!("Nothing may follow `{ending_words}`."),
            RULE_FORM,
        )),
        None => Ok(ending),
    }
}

fn not_here(file: usize, word: &Word) -> Fault {
    Fault::syntax(
        file,
        word.span,
        format!("`{}` is not what a rule has here.", word.text),
        RULE_FORM,
    )
}

/// The words from `from` on against the ones wanted, one for one: the rule ends too soon, or a word is not what its place has.
fn expect_words(
    file: usize,
    line: &Line,
    words: &[Word],
    from: usize,
    wanted: &[RuleWord],
) -> Result<(), Fault> {
    for (offset, want) in wanted.iter().enumerate() {
        let Some(word) = words.get(from + offset) else {
            return Err(too_soon(file, line));
        };
        let fits = match want {
            RuleWord::Field => is_name(&word.text),
            RuleWord::Value => true,
            RuleWord::Literal(literal) => word.text == *literal,
            RuleWord::Target => is_target(&word.text),
        };
        if !fits {
            return Err(if matches!(want, RuleWord::Target) {
                Fault::syntax(
                    file,
                    word.span,
                    format!(
                        "`{}` is not a class and a field, as in `Scenario.verifies`.",
                        word.text
                    ),
                    RULE_FORM,
                )
            } else {
                not_here(file, word)
            });
        }
    }
    Ok(())
}
