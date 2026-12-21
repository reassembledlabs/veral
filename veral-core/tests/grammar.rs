//! Conformance tests (SPEC.md section 9): every production of sections 2.3, 3.1 and 3.2 has a valid fixture and, unless it cannot be
//! invalid on its own, an invalid one, in `tests/fixtures/grammar/`, and a parser function named after it that quotes it.
//! The fixtures are parsed only: the checks of SPEC.md section 5 are not applied to them.
use std::collections::BTreeSet;
use std::path::PathBuf;

const GRAMMAR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/grammar");
const SPEC: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/SPEC.md");
const SCHEMA_PARSER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src/schema_parser.rs");
const DATA_PARSER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src/data.rs");
const LEXER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src/lexer.rs");

/// Which parser reads the fixtures of a production: the schema's or the data's.
#[derive(Clone, Copy)]
enum Side {
    Schema,
    Data,
}

use Side::{Data, Schema};

/// Every production, with the parser that reads its fixtures and, for each invalid fixture, a sentence its error must hold
/// (`None`: the production cannot be invalid on its own, so it has a valid fixture only; SPEC.md section 9 says why).
const PRODUCTIONS: [(&str, Side, Option<&str>); 31] = [
    ("Unhashed", Schema, Some("`unhashed` is written once at most.")),
    ("GateRuleDecl", Schema, Some("is not what a rule has here.")),
    (
        "SummaryDecl",
        Schema,
        Some("A summary line needs a class, `by` and a field."),
    ),
    (
        "RankDecl",
        Schema,
        Some("A rank line needs a class, `by` and a field, a colon and `allow` values."),
    ),
    ("Indent", Data, Some("a line starts with 0, 4 or 8 spaces.")),
    // a comment cannot be invalid on its own: everything after the `#` is text
    ("Comment", Data, None),
    (
        "SlotsDecl",
        Schema,
        Some("A slots line needs a class, `by` and a field, a colon and its slots."),
    ),
    ("SlotLine", Schema, Some("needs `none`, slots or `at least <n>`.")),
    ("ReferencedRuleDecl", Schema, Some("is not a class and a field")),
    ("Pattern", Schema, Some("A pattern is written between slashes.")),
    ("Text", Data, None),
    ("Schema", Schema, None),
    (
        "Declaration",
        Schema,
        Some("does not start an enum, a class, a rule, a slots table, a summary or a rank."),
    ),
    (
        "EnumDecl",
        Schema,
        Some("An enum line needs a name, a colon and its values."),
    ),
    ("EnumValue", Schema, Some("is not a value an enum can hold.")),
    ("ClassDecl", Schema, Some("A class line is `class` and a name.")),
    ("FieldDecl", Schema, Some("`1bad` is not a field name.")),
    (
        "IdField",
        Schema,
        Some("The field `id` has the type `identifier`."),
    ),
    ("OtherField", Schema, Some("The field `size` needs a type.")),
    ("Mark", Schema, Some("A field has one mark at most.")),
    (
        "TypeName",
        Schema,
        Some("The type `identifier` is only for the field `id`."),
    ),
    ("RuleDecl", Schema, Some("`tags` is not what a rule has here.")),
    ("Data", Data, None),
    ("Block", Data, Some("A field line needs a block header above it.")),
    (
        "Header",
        Data,
        Some("A block starts with a class name and an id."),
    ),
    ("ClassName", Data, None),
    (
        "Id",
        Data,
        Some("`id` is a second word on a header line; an id is one word."),
    ),
    ("FieldLine", Data, Some("The field `note` has no value.")),
    ("FieldName", Data, None),
    (
        "Continuation",
        Data,
        Some("This line continues a field, but no field line is above it."),
    ),
    ("ContinuationLine", Data, None),
];

/// An invalid fixture that reaches another error of its production than the table's sentence: (the file name without `.veral`, the
/// sentence its error must hold instead).
const OWN_SENTENCES: [(&str, &str); 1] = [("RuleDecl.invalid-empty", "Nothing may follow `empty`.")];

fn fixture(production: &str, kind: &str) -> PathBuf {
    PathBuf::from(GRAMMAR).join(format!("{production}.{kind}.veral"))
}

/// The invalid fixtures of a production: `<Production>.invalid.veral` and any `<Production>.invalid-<what>.veral`, in name order.
fn invalid_fixtures(production: &str) -> Vec<PathBuf> {
    let prefix = format!("{production}.invalid");
    let mut found: Vec<PathBuf> = std::fs::read_dir(GRAMMAR)
        .expect("the grammar fixtures folder is there")
        .map(|entry| entry.expect("a folder entry").path())
        .filter(|path| {
            let name = path.file_name().and_then(|name| name.to_str()).unwrap_or("");
            name.starts_with(&prefix)
                && path.extension().is_some_and(|extension| extension == "veral")
                && matches!(name[prefix.len()..].chars().next(), Some('.' | '-'))
        })
        .collect();
    found.sort();
    found
}

fn read(path: &PathBuf) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()))
}

/// Parses a text as the schema or as the data; only the syntax.
fn parse(side: Side, path: &PathBuf) -> Result<(), String> {
    let text = read(path);
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("fixture");
    match side {
        Schema => veral_core::model::parse_schema(name, &text).map(|_| ()),
        Data => veral_core::model::parse_data(name, &text).map(|_| ()),
    }
    .map_err(|error| error.to_string())
}

/// The productions the spec defines in its sections 2.3, 3.1 and 3.2: the names before a `::=` there.
fn productions_of_the_spec() -> Vec<String> {
    let spec = std::fs::read_to_string(SPEC).expect("SPEC.md is there");
    let start = spec.find("### 2.3").expect("section 2.3 is in the spec");
    let end = spec.find("\n## 4").expect("section 4 is in the spec");
    spec[start..end]
        .lines()
        .filter_map(|line| line.split_once("::="))
        .map(|(name, _)| name.trim().to_string())
        .filter(|name| !name.is_empty() && name.chars().all(char::is_alphanumeric))
        .collect()
}

/// Spaces made one, so that a production and its quote compare whatever their layout.
fn squeeze(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A line without its `(* ... *)` comment.
fn without_comment(line: &str) -> String {
    match line.find("(*") {
        Some(start) => {
            let end = line.find("*)").map_or(line.len(), |end| end + 2);
            format!("{}{}", &line[..start], &line[end..])
        }
        None => line.to_string(),
    }
}

/// The text of each production of the spec's sections 2.3, 3.1 and 3.2 (`Name ::= expression`, its `|` continuation lines
/// joined, comments left out), by name.
fn production_texts() -> std::collections::BTreeMap<String, String> {
    let spec = std::fs::read_to_string(SPEC).expect("SPEC.md is there");
    let start = spec.find("### 2.3").expect("section 2.3 is in the spec");
    let end = spec.find("\n## 4").expect("section 4 is in the spec");
    let mut texts = std::collections::BTreeMap::new();
    let mut current: Option<String> = None;
    for line in spec[start..end].lines() {
        let line = without_comment(line);
        let defined = line
            .split_once("::=")
            .map(|(name, rhs)| (name.trim().to_string(), rhs))
            .filter(|(name, _)| !name.is_empty() && name.chars().all(char::is_alphanumeric));
        if let Some((name, rhs)) = defined {
            texts.insert(name.clone(), format!("{name} ::= {rhs}"));
            current = Some(name);
        } else if let Some(name) = current.clone().filter(|_| line.trim_start().starts_with('|')) {
            if let Some(text) = texts.get_mut(&name) {
                text.push(' ');
                text.push_str(line.trim());
            }
        } else {
            current = None;
        }
    }
    texts
        .into_iter()
        .map(|(name, text)| (name, squeeze(&text)))
        .collect()
}

/// The doc comment above `fn <function>`, as one line: the `///` lines joined, the backticks left out.
fn doc_comment_of(source: &str, function: &str) -> Option<String> {
    let lines: Vec<&str> = source.lines().collect();
    let at = lines.iter().position(|line| {
        line.contains(&format!("fn {function}(")) || line.contains(&format!("fn {function}<"))
    })?;
    let mut doc: Vec<&str> = Vec::new();
    for line in lines[..at].iter().rev() {
        let line = line.trim_start();
        match line.strip_prefix("///") {
            Some(text) => doc.push(text),
            None if line.starts_with("#[") => {}
            None => break,
        }
    }
    doc.reverse();
    Some(squeeze(&doc.join(" ").replace('`', "")))
}

/// `EnumDecl` is `enum_decl`.
fn snake_case(production: &str) -> String {
    let mut out = String::new();
    for (index, c) in production.chars().enumerate() {
        if c.is_uppercase() && index > 0 {
            out.push('_');
        }
        out.extend(c.to_lowercase());
    }
    out
}

#[test]
fn every_production_has_its_conformance_fixtures() {
    let spec: BTreeSet<String> = productions_of_the_spec().into_iter().collect();
    let table: BTreeSet<String> = PRODUCTIONS
        .iter()
        .map(|(name, _, _)| (*name).to_string())
        .collect();
    assert_eq!(
        spec, table,
        "the productions of the spec and of this table must be the same"
    );
    for (name, _, invalid) in PRODUCTIONS {
        assert!(fixture(name, "valid").is_file(), "{name} has no valid fixture");
        assert_eq!(
            !invalid_fixtures(name).is_empty(),
            invalid.is_some(),
            "{name}: an invalid fixture exists exactly when the table gives it a sentence"
        );
    }
}

#[test]
fn every_valid_fixture_parses() {
    for (name, side, _) in PRODUCTIONS {
        if let Err(message) = parse(side, &fixture(name, "valid")) {
            panic!("{name}.valid.veral must parse, and does not:\n{message}");
        }
    }
}

#[test]
fn every_invalid_fixture_is_refused_with_its_productions_message() {
    for (name, side, invalid) in PRODUCTIONS {
        let Some(sentence) = invalid else { continue };
        for path in invalid_fixtures(name) {
            let stem = path.file_stem().and_then(|stem| stem.to_str()).unwrap_or("");
            let sentence = OWN_SENTENCES
                .iter()
                .find(|(file, _)| *file == stem)
                .map_or(sentence, |(_, own)| *own);
            match parse(side, &path) {
                Ok(()) => panic!("{} must be refused, and parses", path.display()),
                Err(message) => {
                    assert!(message.starts_with("error: syntax\n"), "{name}: {message}");
                    assert!(
                        message.contains(sentence),
                        "{}: want `{sentence}` in:\n{message}",
                        path.display()
                    );
                }
            }
        }
    }
}

#[test]
fn every_production_is_quoted_by_a_parser_function_named_after_it() {
    let schema_parser = std::fs::read_to_string(SCHEMA_PARSER).expect("the schema parser is there");
    let data_parser = std::fs::read_to_string(DATA_PARSER).expect("the data parser is there");
    let lexer = std::fs::read_to_string(LEXER).expect("the lexer is there");
    let texts = production_texts();
    for (name, side, _) in PRODUCTIONS {
        // `Indent` is a lexical production: the lexer reads it
        let source = match (name, side) {
            ("Indent" | "Comment", _) => &lexer,
            (_, Schema) => &schema_parser,
            (_, Data) => &data_parser,
        };
        let function = snake_case(name);
        let quote = doc_comment_of(source, &function)
            .unwrap_or_else(|| panic!("{name}: there is no `fn {function}` in the parser"));
        let production = &texts[name];
        assert!(
            quote.contains(production.as_str()),
            "{name}: the doc comment of `{function}` must quote the production of the spec exactly.\nspec:  {production}\nquote: {quote}"
        );
    }
}
