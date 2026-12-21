//! The round trip (SPEC.md section 9): a generator of our own, seeded and deterministic, walks the grammar of sections 3.1 and 3.2 to
//! build a model; a printer prints it as text; the parser reads the text back. For each seed in a fixed list the parsed model
//! must equal the generated one, and parse, print, parse must give the same model. A failure prints its seed and the text.
//!
//! No `proptest`: if failures get hard to read, the case for shrinking can be taken up then.
use std::collections::BTreeMap;
use std::fmt::Write;
use veral_core::model::{
    BlockModel, ClassModel, DataModel, EnumModel, FieldLineModel, FieldModel, GateRuleModel, Mark, Presence,
    RankModel, ReferencedRuleModel, RuleModel, SchemaModel, SlotLineModel, SlotSpecModel, SlotTableModel,
    SummaryModel, parse_data, parse_schema,
};

/// The fixed list of seeds: 0 to 299.
const SEEDS: std::ops::Range<u64> = 0..300;

/// The characters of the words of values, ids and class names in data: no whitespace, some marks, some that are not ASCII.
const WORD_CHARS: &[char] = &[
    'a', 'b', 'c', 'x', 'y', 'z', 'A', 'Z', '0', '1', '9', '-', '_', '.', '/', '|', ':', ',', '=', '\u{e9}',
    '\u{df}', '\u{65e5}',
];
const NAME_FIRST: &[char] = &['a', 'b', 'c', 'e', 'i', 'k', 'q', 'r', 'z', 'A', 'M', 'Z'];
const NAME_REST: &[char] = &['a', 'e', 'r', 'z', 'B', 'Q', '0', '7', '_'];
const VALUE_CHARS: &[char] = &['a', 'b', 'z', 'A', 'Q', '0', '9', '_', '-'];
/// Patterns (the text between the slashes): with a slash inside, with a space, with an alternation.
const PATTERNS: &[&str] = &[
    "I-[0-9]+",
    "[a-z]{2}-[0-9]+",
    "a/b",
    "x//y",
    "/",
    "a b",
    "(x|y)z?",
    ".+",
    "R-[0-9]+|S-[0-9]+",
];

/// splitmix64: small, fast, the same on every machine.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number from 0 to `n - 1`.
    fn below(&mut self, n: usize) -> usize {
        let n = u64::try_from(n).expect("a small number");
        usize::try_from(self.next() % n).expect("a small number")
    }

    /// True `percent` times in a hundred.
    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }

    fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.below(items.len())]
    }

    fn between(&mut self, low: usize, high: usize) -> usize {
        low + self.below(high - low + 1)
    }

    fn chars(&mut self, from: &[char], len: usize) -> String {
        (0..len).map(|_| self.pick(from)).collect()
    }
}

// ---- the generator: walks the productions of SPEC.md section 3 ----

/// The words of the rule grammar and the slots of a requirement, each with the construct the reach test counts: names of a field
/// or of a rule's fields that the positional grammar must read as names (SPEC.md 3.1).
const KEYWORDS: [(&str, &str); 12] = [
    ("referenced", "a field or rule field named `referenced`"),
    ("by", "a field or rule field named `by`"),
    ("or", "a field or rule field named `or`"),
    ("verifies", "a field or rule field named `verifies`"),
    ("slots", "a field or rule field named `slots`"),
    ("if", "a field or rule field named `if`"),
    ("then", "a field or rule field named `then`"),
    ("not", "a field or rule field named `not`"),
    ("empty", "a field or rule field named `empty`"),
    ("when", "a field or rule field named `when`"),
    ("while", "a field or rule field named `while`"),
    ("where", "a field or rule field named `where`"),
];

/// `Name ::= Letter ( Letter | Digit | '_' )*`; one in seven starts with `id`, as `idx` does (`id` is a prefix of it).
fn name(rng: &mut Rng) -> String {
    if rng.chance(8) {
        return rng.pick(&KEYWORDS.map(|(keyword, _)| keyword)).to_string();
    }
    let len = rng.below(6);
    if rng.chance(15) {
        return format!("id{}", rng.chars(NAME_REST, len.min(3)));
    }
    let first = rng.pick(NAME_FIRST);
    format!("{first}{}", rng.chars(NAME_REST, len))
}

/// `Word ::= ( Char - S )+`
fn word(rng: &mut Rng, longest: usize) -> String {
    let len = rng.between(1, longest);
    rng.chars(WORD_CHARS, len)
}

/// `Text`: words joined by one space, or now and then by two (a text may hold a run of spaces).
fn text(rng: &mut Rng) -> String {
    let count = rng.between(1, 5);
    let mut text = word(rng, 6);
    for _ in 1..count {
        text.push_str(if rng.chance(15) { "  " } else { " " });
        text.push_str(&word(rng, 6));
    }
    text
}

fn field_model(rng: &mut Rng, is_id: bool) -> FieldModel {
    if is_id {
        let pattern = rng.chance(50).then(|| rng.pick(PATTERNS).to_string());
        return FieldModel {
            name: "id".to_string(),
            mark: Mark::One,
            type_name: "identifier".to_string(),
            pattern,
            unhashed: false,
        };
    }
    let mut field_name = name(rng);
    if field_name == "id" {
        field_name.push('x');
    }
    let mut type_name = match rng.below(10) {
        0..=3 => "text".to_string(),
        4 => "identifier".to_string(),
        _ => name(rng),
    };
    if type_name == "identifier" {
        type_name.push('x');
    }
    FieldModel {
        name: field_name,
        mark: rng.pick(&[Mark::One, Mark::Optional, Mark::Many, Mark::OneOrMore]),
        type_name,
        pattern: None,
        unhashed: rng.chance(25),
    }
}

/// `Schema ::= Declaration*`
fn schema_model(rng: &mut Rng) -> SchemaModel {
    let enums = (0..rng.below(4))
        .map(|_| EnumModel {
            name: name(rng),
            values: (0..rng.between(1, 4))
                .map(|_| {
                    let len = rng.between(1, 5);
                    rng.chars(VALUE_CHARS, len)
                })
                .collect(),
        })
        .collect();
    let classes = (0..rng.below(4))
        .map(|_| {
            let mut fields: Vec<FieldModel> = (0..rng.below(5)).map(|_| field_model(rng, false)).collect();
            if rng.chance(60) {
                // the id field is anywhere in the class
                let at = rng.below(fields.len() + 1);
                fields.insert(at, field_model(rng, true));
            }
            ClassModel {
                name: name(rng),
                fields,
            }
        })
        .collect();
    let rules = (0..rng.below(3))
        .map(|_| RuleModel {
            class: name(rng),
            when_field: name(rng),
            value: word(rng, 6),
            then_field: name(rng),
            presence: match rng.below(3) {
                0 => Presence::Empty,
                1 => Presence::NotEmpty,
                _ => Presence::NotPlaceholder,
            },
        })
        .collect();
    let referenced_rules = (0..rng.below(3))
        .map(|_| ReferencedRuleModel {
            class: name(rng),
            when_field: name(rng),
            value: word(rng, 6),
            other_class: name(rng),
            other_field: name(rng),
            escape_field: if rng.chance(60) { Some(name(rng)) } else { None },
        })
        .collect();
    let slot_tables = (0..rng.below(3)).map(|_| slot_table_model(rng)).collect();
    let gate_rules = (0..rng.below(3))
        .map(|_| GateRuleModel {
            class: name(rng),
            when_field: name(rng),
            value: word(rng, 6),
            ref_field: name(rng),
            target_field: name(rng),
            target_value: word(rng, 6),
        })
        .collect();
    let summaries = (0..rng.below(3))
        .map(|_| SummaryModel {
            class: name(rng),
            by_field: name(rng),
        })
        .collect();
    let ranks = (0..rng.below(3))
        .map(|_| RankModel {
            class: name(rng),
            by_field: name(rng),
            allow: enum_values(rng, 1, 4),
            require: if rng.chance(50) {
                enum_values(rng, 1, 3)
            } else {
                Vec::new()
            },
        })
        .collect();
    SchemaModel {
        enums,
        classes,
        rules,
        referenced_rules,
        slot_tables,
        gate_rules,
        summaries,
        ranks,
    }
}

/// `low` to `high - 1` enum values (the characters of `EnumValue`, so never `allow` or `require`).
fn enum_values(rng: &mut Rng, low: usize, high: usize) -> Vec<String> {
    (0..rng.between(low, high))
        .map(|_| {
            let len = rng.between(1, 5);
            rng.chars(VALUE_CHARS, len)
        })
        .collect()
}

/// `SlotsDecl`: a class, an enum field, a group of slots and lines for enum values. A slot is never called `none` or `at`, which
/// start the other two kinds of slot line (the generator's names cannot spell them).
fn slot_table_model(rng: &mut Rng) -> SlotTableModel {
    let group_size = rng.between(1, 4);
    let lines = (0..rng.below(4))
        .map(|_| {
            let len = rng.between(1, 5);
            SlotLineModel {
                value: rng.chars(VALUE_CHARS, len),
                spec: match rng.below(3) {
                    0 => SlotSpecModel::None,
                    1 => SlotSpecModel::Only((0..rng.between(1, 3)).map(|_| name(rng)).collect()),
                    _ => SlotSpecModel::AtLeast(rng.below(12)),
                },
            }
        })
        .collect();
    SlotTableModel {
        class: name(rng),
        by_field: name(rng),
        group: (0..group_size).map(|_| name(rng)).collect(),
        lines,
    }
}

/// `Data ::= Block*`
fn data_model(rng: &mut Rng) -> DataModel {
    let blocks = (0..rng.below(5))
        .map(|_| BlockModel {
            class: word(rng, 6),
            id: word(rng, 6),
            fields: (0..rng.below(5))
                .map(|_| FieldLineModel {
                    name: word(rng, 6),
                    value: text(rng),
                })
                .collect(),
        })
        .collect();
    DataModel { blocks }
}

// ---- the printer: one layout among those the grammar allows, chosen by the same generator ----

/// `S+` or `S*`: between `low` and `high` spaces.
fn spaces(rng: &mut Rng, low: usize, high: usize) -> String {
    " ".repeat(rng.between(low, high))
}

/// A line, and sometimes an empty (or all-space) line after it: empty lines are allowed anywhere.
fn push_line(out: &mut String, rng: &mut Rng, line: &str) {
    out.push_str(line);
    out.push('\n');
    // a whole-line comment at depth 0 or 4: the model has no comments, so the parsed model must not show it (SPEC.md 2.2)
    if rng.chance(10) {
        let indent = if rng.chance(50) { "" } else { "    " };
        let words = rng.between(0, 3);
        let comment = format!("{indent}# {}\n", rng.chars(WORD_CHARS, words));
        out.push_str(&comment);
    }
    if rng.chance(15) {
        out.push_str(&spaces(rng, 0, 6));
        out.push('\n');
    }
}

/// The start of a text: a byte order mark now and then, an empty line now and then.
fn start_of_text(rng: &mut Rng) -> String {
    let mut out = String::new();
    if rng.chance(10) {
        out.push('\u{feff}');
    }
    if rng.chance(15) {
        out.push_str(&spaces(rng, 0, 3));
        out.push('\n');
    }
    out
}

/// The end of a text: CRLF line ends instead of LF now and then.
fn end_of_text(rng: &mut Rng, text: String) -> String {
    if rng.chance(20) {
        text.replace('\n', "\r\n")
    } else {
        text
    }
}

/// The text of one field declaration: the name, its mark, the type, then a pattern or the word `unhashed`.
fn field_line(field: &FieldModel, rng: &mut Rng) -> String {
    let mark = match field.mark {
        Mark::One => "",
        Mark::Optional => "?",
        Mark::Many => "*",
        Mark::OneOrMore => "+",
    };
    let mut line = format!("    {}{mark}{}{}", field.name, spaces(rng, 1, 3), field.type_name);
    if let Some(pattern) = &field.pattern {
        line.push_str(&spaces(rng, 1, 3));
        line.push('/');
        line.push_str(pattern);
        line.push('/');
    }
    if field.unhashed {
        line.push_str(&spaces(rng, 1, 3));
        line.push_str("unhashed");
    }
    line
}

fn print_schema(model: &SchemaModel, rng: &mut Rng) -> String {
    let mut out = start_of_text(rng);
    for e in &model.enums {
        let mut line = format!(
            "enum{}{}{}:{}",
            spaces(rng, 1, 3),
            e.name,
            spaces(rng, 0, 2),
            spaces(rng, 0, 2)
        );
        for (index, value) in e.values.iter().enumerate() {
            if index > 0 {
                line.push_str(&spaces(rng, 0, 2));
                line.push('|');
                line.push_str(&spaces(rng, 0, 2));
            }
            line.push_str(value);
        }
        push_line(&mut out, rng, &line);
    }
    for class in &model.classes {
        let line = format!("class{}{}", spaces(rng, 1, 3), class.name);
        push_line(&mut out, rng, &line);
        for field in &class.fields {
            let line = field_line(field, rng);
            push_line(&mut out, rng, &line);
        }
    }
    for rule in &model.rules {
        let tail = match rule.presence {
            Presence::NotEmpty => format!("not{}empty", spaces(rng, 1, 3)),
            Presence::Empty => "empty".to_string(),
            Presence::NotPlaceholder => format!("not{}placeholder", spaces(rng, 1, 3)),
        };
        let line = format!(
            "rule{}{}{}:{}if{}{}{}={}{}{}then{}{}{}{tail}",
            spaces(rng, 1, 3),
            rule.class,
            spaces(rng, 0, 2),
            spaces(rng, 0, 2),
            spaces(rng, 1, 3),
            rule.when_field,
            spaces(rng, 1, 3),
            spaces(rng, 1, 3),
            rule.value,
            spaces(rng, 1, 3),
            spaces(rng, 1, 3),
            rule.then_field,
            spaces(rng, 1, 3),
        );
        push_line(&mut out, rng, &line);
    }
    for rule in &model.referenced_rules {
        let mut line = format!(
            "rule{}{}{}:{}if{}{}{}={}{}{}then{}referenced{}by{}{}.{}",
            spaces(rng, 1, 3),
            rule.class,
            spaces(rng, 0, 2),
            spaces(rng, 0, 2),
            spaces(rng, 1, 3),
            rule.when_field,
            spaces(rng, 1, 3),
            spaces(rng, 1, 3),
            rule.value,
            spaces(rng, 1, 3),
            spaces(rng, 1, 3),
            spaces(rng, 1, 3),
            spaces(rng, 1, 3),
            rule.other_class,
            rule.other_field,
        );
        if let Some(escape) = &rule.escape_field {
            let _ = write!(
                line,
                "{}or{}{}{}not{}empty",
                spaces(rng, 1, 3),
                spaces(rng, 1, 3),
                escape,
                spaces(rng, 1, 3),
                spaces(rng, 1, 3),
            );
        }
        push_line(&mut out, rng, &line);
    }
    out.push_str(&outcome_forms(model, rng));
    for table in &model.slot_tables {
        print_slot_table(table, rng, &mut out);
    }
    end_of_text(rng, out)
}

/// The gate rules, the summaries and the rank declarations of a schema, printed with random spacing.
fn outcome_forms(model: &SchemaModel, rng: &mut Rng) -> String {
    let mut out = String::new();
    for rule in &model.gate_rules {
        let line = format!(
            "rule{}{}{}:{}if{}{}{}={}{}{}then{}every{}{}{}has{}{}{}={}{}",
            spaces(rng, 1, 3),
            rule.class,
            spaces(rng, 0, 2),
            spaces(rng, 0, 2),
            spaces(rng, 1, 3),
            rule.when_field,
            spaces(rng, 1, 3),
            spaces(rng, 1, 3),
            rule.value,
            spaces(rng, 1, 3),
            spaces(rng, 1, 3),
            spaces(rng, 1, 3),
            rule.ref_field,
            spaces(rng, 1, 3),
            spaces(rng, 1, 3),
            rule.target_field,
            spaces(rng, 1, 3),
            spaces(rng, 1, 3),
            rule.target_value,
        );
        push_line(&mut out, rng, &line);
    }
    for summary in &model.summaries {
        let line = format!(
            "summary{}{}{}by{}{}",
            spaces(rng, 1, 3),
            summary.class,
            spaces(rng, 1, 3),
            spaces(rng, 1, 3),
            summary.by_field
        );
        push_line(&mut out, rng, &line);
    }
    for rank in &model.ranks {
        let mut line = format!(
            "rank{}{}{}by{}{}{}:{}allow",
            spaces(rng, 1, 3),
            rank.class,
            spaces(rng, 1, 3),
            spaces(rng, 1, 3),
            rank.by_field,
            spaces(rng, 0, 2),
            spaces(rng, 0, 2),
        );
        for value in &rank.allow {
            let _ = write!(line, "{}{value}", spaces(rng, 1, 3));
        }
        if !rank.require.is_empty() {
            let _ = write!(line, "{},{}require", spaces(rng, 0, 2), spaces(rng, 0, 2));
            for value in &rank.require {
                let _ = write!(line, "{}{value}", spaces(rng, 1, 3));
            }
        }
        push_line(&mut out, rng, &line);
    }
    out
}

fn print_slot_table(table: &SlotTableModel, rng: &mut Rng, out: &mut String) {
    let mut header = format!(
        "slots{}{}{}by{}{}{}:{}",
        spaces(rng, 1, 3),
        table.class,
        spaces(rng, 1, 3),
        spaces(rng, 1, 3),
        table.by_field,
        spaces(rng, 0, 2),
        spaces(rng, 0, 2)
    );
    for (index, slot) in table.group.iter().enumerate() {
        if index > 0 {
            let bar = format!("{}|{}", spaces(rng, 0, 2), spaces(rng, 0, 2));
            header.push_str(&bar);
        }
        header.push_str(slot);
    }
    push_line(out, rng, &header);
    for line in &table.lines {
        let spec = match &line.spec {
            SlotSpecModel::None => "none".to_string(),
            SlotSpecModel::Only(slots) => slots.join(spaces(rng, 1, 3).as_str()),
            SlotSpecModel::AtLeast(count) => {
                format!("at{}least{}{count}", spaces(rng, 1, 3), spaces(rng, 1, 3))
            }
        };
        let gap = spaces(rng, 1, 3);
        push_line(out, rng, &format!("    {}{gap}{spec}", line.value));
    }
}

fn print_data(model: &DataModel, rng: &mut Rng) -> String {
    let mut out = start_of_text(rng);
    for block in &model.blocks {
        let header = format!("{}{}{}", block.class, spaces(rng, 1, 3), block.id);
        push_line(&mut out, rng, &header);
        for field in &block.fields {
            let words: Vec<&str> = field.value.split(' ').collect();
            // a text with a run of spaces is printed on one line: a continuation joins with one space
            let on_the_line = if field.value.contains("  ") {
                words.len()
            } else {
                rng.below(words.len() + 1)
            };
            let mut first = format!("    {}", field.name);
            if on_the_line > 0 {
                first.push_str(&spaces(rng, 1, 3));
                first.push_str(&words[..on_the_line].join(" "));
            }
            push_line(&mut out, rng, &first);
            let mut rest = &words[on_the_line..];
            while !rest.is_empty() {
                let count = rng.between(1, 3).min(rest.len());
                // a continuation line starts with exactly 8 spaces (SPEC.md `Continuation`)
                push_line(&mut out, rng, &format!("        {}", rest[..count].join(" ")));
                rest = &rest[count..];
            }
        }
    }
    end_of_text(rng, out)
}

// ---- the tests ----

#[test]
fn parse_then_print_then_parse_gives_the_same_schema_model_for_each_seed() {
    for seed in SEEDS {
        let model = schema_model(&mut Rng(seed));
        let text = print_schema(&model, &mut Rng(seed));
        let parsed = parse_schema("printed.veral", &text).unwrap_or_else(|error| {
            panic!("seed {seed}: the printed schema does not parse:\n{error}\n{text}")
        });
        assert_eq!(
            parsed, model,
            "seed {seed}: the parsed schema is not the generated one:\n{text}"
        );
        let again_text = print_schema(&parsed, &mut Rng(seed ^ 0xFFFF));
        let again = parse_schema("printed.veral", &again_text).unwrap_or_else(|error| {
            panic!("seed {seed}: the second print does not parse:\n{error}\n{again_text}")
        });
        assert_eq!(
            again, parsed,
            "seed {seed}: parse, print, parse changed the schema:\n{again_text}"
        );
    }
}

#[test]
fn parse_then_print_then_parse_gives_the_same_data_model_for_each_seed() {
    for seed in SEEDS {
        let model = data_model(&mut Rng(seed));
        let text = print_data(&model, &mut Rng(seed));
        let parsed = parse_data("printed.veral", &text)
            .unwrap_or_else(|error| panic!("seed {seed}: the printed data does not parse:\n{error}\n{text}"));
        assert_eq!(
            parsed, model,
            "seed {seed}: the parsed data is not the generated one:\n{text}"
        );
        let again_text = print_data(&parsed, &mut Rng(seed ^ 0xFFFF));
        let again = parse_data("printed.veral", &again_text).unwrap_or_else(|error| {
            panic!("seed {seed}: the second print does not parse:\n{error}\n{again_text}")
        });
        assert_eq!(
            again, parsed,
            "seed {seed}: parse, print, parse changed the data:\n{again_text}"
        );
    }
}

/// Counts a construct each time it is seen.
fn note(seen: &mut BTreeMap<&'static str, usize>, construct: &'static str, found: bool) {
    *seen.entry(construct).or_insert(0) += usize::from(found);
}

/// The lines of a printed text without the empty ones.
fn full_lines(text: &str) -> Vec<&str> {
    text.lines().filter(|line| !line.trim().is_empty()).collect()
}

type Seen = BTreeMap<&'static str, usize>;

/// The slot tables of a schema, by named construct.
fn slot_table_constructs(seen: &mut Seen, schema: &SchemaModel) {
    for table in &schema.slot_tables {
        note(seen, "a slot table", true);
        note(seen, "a slot table with several slots", table.group.len() > 1);
        for line in &table.lines {
            note(seen, "a slot line `none`", line.spec == SlotSpecModel::None);
            note(
                seen,
                "a slot line that lists slots",
                matches!(line.spec, SlotSpecModel::Only(_)),
            );
            note(
                seen,
                "a slot line `at least`",
                matches!(line.spec, SlotSpecModel::AtLeast(_)),
            );
        }
    }
}

/// What the schema of a seed holds, by named construct.
#[allow(clippy::too_many_lines)] // a list of the constructs the generator must reach, one note for each
fn schema_constructs(number: u64) -> Seen {
    let mut seen = Seen::new();
    {
        let schema = schema_model(&mut Rng(number));
        note(&mut seen, "an enum", !schema.enums.is_empty());
        note(&mut seen, "a rule", !schema.rules.is_empty());
        note(
            &mut seen,
            "a referenced-by rule",
            !schema.referenced_rules.is_empty(),
        );
        note(
            &mut seen,
            "a referenced-by rule with no or part",
            schema
                .referenced_rules
                .iter()
                .any(|rule| rule.escape_field.is_none()),
        );
        note(
            &mut seen,
            "a placeholder rule",
            schema
                .rules
                .iter()
                .any(|rule| rule.presence == Presence::NotPlaceholder),
        );
        note(&mut seen, "a gate rule", !schema.gate_rules.is_empty());
        note(&mut seen, "a summary", !schema.summaries.is_empty());
        note(
            &mut seen,
            "a rank with require",
            schema.ranks.iter().any(|rank| !rank.require.is_empty()),
        );
        note(
            &mut seen,
            "a rank with no require",
            schema.ranks.iter().any(|rank| rank.require.is_empty()),
        );
        slot_table_constructs(&mut seen, &schema);
        let comments = print_schema(&schema, &mut Rng(number))
            .lines()
            .filter(|l| l.starts_with('#'))
            .count();
        note(&mut seen, "a comment line in a schema", comments > 0);
        for (keyword, construct) in KEYWORDS {
            let in_a_class = schema
                .classes
                .iter()
                .any(|class| class.fields.iter().any(|field| field.name == keyword));
            let in_a_rule = schema
                .rules
                .iter()
                .any(|rule| rule.when_field == keyword || rule.then_field == keyword);
            note(&mut seen, construct, in_a_class);
            note(&mut seen, construct, in_a_rule);
        }
        note(
            &mut seen,
            "a rule that wants its field empty",
            schema.rules.iter().any(|rule| rule.presence == Presence::Empty),
        );
        note(
            &mut seen,
            "a rule that wants its field not empty",
            schema
                .rules
                .iter()
                .any(|rule| rule.presence == Presence::NotEmpty),
        );
        for class in &schema.classes {
            note(&mut seen, "a class", true);
            let at = class.fields.iter().position(|field| field.name == "id");
            note(
                &mut seen,
                "an id field that is not the first field",
                at.is_some_and(|at| at > 0),
            );
            for field in &class.fields {
                note(&mut seen, "the mark none", field.mark == Mark::One);
                note(&mut seen, "the mark ?", field.mark == Mark::Optional);
                note(&mut seen, "the mark *", field.mark == Mark::Many);
                note(&mut seen, "the mark +", field.mark == Mark::OneOrMore);
                note(&mut seen, "the mark unhashed", field.unhashed);
                note(
                    &mut seen,
                    "a field named like `idx`, which starts with `id`",
                    field.name.starts_with("id") && field.name != "id",
                );
                note(
                    &mut seen,
                    "a type named like `identifierx`, which starts with `identifier`",
                    field.type_name.starts_with("identifier") && field.type_name != "identifier",
                );
                let pattern = field.pattern.as_deref().unwrap_or("");
                note(&mut seen, "a pattern", field.pattern.is_some());
                note(&mut seen, "a pattern with a slash inside", pattern.contains('/'));
                note(&mut seen, "a pattern with a space inside", pattern.contains(' '));
            }
        }
        let schema_text = print_schema(&schema, &mut Rng(number));
        note(
            &mut seen,
            "a schema with CRLF line ends",
            schema_text.contains("\r\n"),
        );
        note(
            &mut seen,
            "a schema with a byte order mark",
            schema_text.starts_with('\u{feff}'),
        );
    }
    seen
}

/// What the data of a seed holds, by named construct.
fn data_constructs(number: u64) -> Seen {
    let mut seen = Seen::new();
    {
        let data = data_model(&mut Rng(number));
        note(&mut seen, "a block", !data.blocks.is_empty());
        let values = data
            .blocks
            .iter()
            .flat_map(|block| &block.fields)
            .map(|field| field.value.as_str());
        for value in values {
            note(
                &mut seen,
                "a value with a run of two spaces",
                value.contains("  "),
            );
            note(&mut seen, "a value of several words", value.contains(' '));
        }
        let text = print_data(&data, &mut Rng(number));
        note(&mut seen, "a text with CRLF line ends", text.contains("\r\n"));
        note(
            &mut seen,
            "a text with a byte order mark",
            text.starts_with('\u{feff}'),
        );
        note(
            &mut seen,
            "a text that starts with an empty line",
            text.trim_start_matches('\u{feff}').starts_with(' ')
                || text.trim_start_matches('\u{feff}').starts_with(['\n', '\r']),
        );
        note(
            &mut seen,
            "a text with a character that is not ASCII",
            !text.is_ascii(),
        );
        note(
            &mut seen,
            "a comment line at depth 0 in data",
            text.lines().any(|line| line.starts_with('#')),
        );
        note(
            &mut seen,
            "a comment line at depth 4 in data",
            text.lines().any(|line| line.starts_with("    #")),
        );
        let lines = full_lines(&text);
        for pair in lines.windows(2) {
            let is_field_alone =
                pair[0].starts_with("    ") && !pair[0].starts_with("     ") && !pair[0].trim().contains(' ');
            note(
                &mut seen,
                "a value that is all on continuation lines",
                is_field_alone && pair[1].starts_with("        "),
            );
            note(
                &mut seen,
                "a continuation of two or more lines",
                pair[0].starts_with("        ") && pair[1].starts_with("        "),
            );
        }
        note(
            &mut seen,
            "an empty line",
            text.lines().any(|line| line.trim().is_empty()),
        );
    }
    seen
}

#[test]
fn the_generator_reaches_every_named_construct_so_the_round_trip_is_not_empty() {
    let mut seen = Seen::new();
    for seed in SEEDS {
        for (construct, count) in schema_constructs(seed).into_iter().chain(data_constructs(seed)) {
            *seen.entry(construct).or_insert(0) += count;
        }
    }
    for (construct, count) in &seen {
        assert!(*count > 0, "the generator never made: {construct}");
    }
    assert!(
        seen.len() >= 24,
        "the list of named constructs is complete: {seen:?}"
    );
}
