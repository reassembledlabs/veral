//! `veral emit` (SPEC.md section 12): the checked files as one JSON object, `veral-spec/1`. The `.veral` files stay the only truth;
//! the output is a build artifact for other tools to read. It holds no timestamp, no absolute path and nothing a model wrote.
//!
//! The hashes are `h2` (SPEC.md 12.2): SHA-256 over bytes that this file builds by hand, never over JSON, so the hash does not
//! depend on how the JSON is printed.
use crate::data::{Block, DataFile};
use crate::report::{NOT_CHECKED, checked_parts};
use crate::schema::{Class, Schema, TypeKind};
use crate::show;
use crate::span::SourceFile;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::cmp::Ordering;
use std::fmt::Write;

/// The `format` field of the output: the name and the major version.
const FORMAT: &str = "veral-spec/1";
/// The `hash_scheme` field: one token, so that a change of the hash rule is visible.
const HASH_SCHEME: &str = "h2";
/// The spec name in a qualified id when `--spec` was not given.
const NO_SPEC: &str = "_";

/// A data file as emit records it: its name relative to the working folder and its bytes.
pub(crate) struct Source {
    pub file: String,
    pub bytes: Vec<u8>,
}

/// One item of the output: a block, or the rank block of a class.
struct Entry<'a> {
    class: &'a str,
    id: &'a str,
    /// The definition of the class; `None` for a rank block.
    definition: Option<&'a Class>,
    /// The place of the data file among the data files.
    source: usize,
    /// The line of the header.
    line: usize,
    /// The `(name, value)` pairs in the order written, with the line of each. A rank block has one pair for each id.
    written: Vec<(&'a str, &'a str, usize)>,
    block: &'a Block,
}

/// The text of the output, for a schema and data files that passed every check. `spec` is the name from `--spec`. `Err` is a
/// failure to write the JSON; it is never turned into an empty file.
pub(crate) fn emit(
    schema: &Schema,
    schema_source: &SourceFile,
    files: &[DataFile],
    sources: &[Source],
    spec: Option<&str>,
) -> Result<String, String> {
    let schema_hash = h2(schema_text(schema_source).as_bytes());
    let entries = entries(schema, files);
    let hashes: Vec<String> = entries.iter().map(|entry| item_hash(schema, entry)).collect();
    let digest = digest(&schema_hash, &entries, &hashes);
    let items: Vec<Value> = entries
        .iter()
        .zip(&hashes)
        .map(|(entry, hash)| item(schema, files, entry, hash, spec.unwrap_or(NO_SPEC)))
        .collect();
    let output = json!({
        "format": FORMAT,
        "hash_scheme": HASH_SCHEME,
        "produced_by": { "tool": "veral", "version": env!("CARGO_PKG_VERSION") },
        "spec": spec,
        "schema_hash": schema_hash,
        "digest": digest,
        "items": items,
        "links": links(schema, &entries),
        "checked": checked_parts(schema),
        "not_checked": NOT_CHECKED.split("; ").collect::<Vec<_>>(),
        "map": {
            "sources": sources
                .iter()
                .map(|source| json!({ "file": source.file, "hash": h2(&source.bytes) }))
                .collect::<Vec<_>>(),
            "at": entries.iter().map(at).collect::<Vec<_>>(),
        },
    });
    let mut text = serde_json::to_string_pretty(&output)
        .map_err(|reason| format!("veral: cannot write the compiled form as JSON: {reason}"))?;
    text.push('\n');
    Ok(text)
}

/// `h2:` and the lowercase hex SHA-256 of the bytes.
fn h2(bytes: &[u8]) -> String {
    let mut text = format!("{HASH_SCHEME}:");
    for byte in Sha256::digest(bytes).as_slice() {
        let _ = write!(text, "{byte:02x}");
    }
    text
}

/// The schema's lines without comment lines and blank lines, each ending in a newline. A line that continues a value (8 spaces)
/// starts with text even when that text starts with `#`. Trailing spaces are dropped, as the lexer drops them.
fn schema_text(source: &SourceFile) -> String {
    let mut text = String::new();
    for raw in &source.lines {
        let line = raw.trim_end_matches(' ');
        let indent = line.len() - line.trim_start_matches(' ').len();
        if line.is_empty() || (indent != 8 && line.trim_start_matches(' ').starts_with('#')) {
            continue;
        }
        text.push_str(line);
        text.push('\n');
    }
    text
}

/// The items, in output order: the classes in the schema's order, each by id in numeric-aware order, the rank blocks last.
fn entries<'a>(schema: &'a Schema, files: &'a [DataFile]) -> Vec<Entry<'a>> {
    let blocks = || {
        files
            .iter()
            .flat_map(|data| data.blocks.iter().map(move |block| (data.file - 1, block)))
    };
    let mut entries = Vec::new();
    for class in &schema.classes {
        let mut of_class: Vec<Entry<'a>> = blocks()
            .filter(|(_, block)| block.class.text == class.name.text)
            .map(|(source, block)| Entry {
                class: &class.name.text,
                id: &block.id.text,
                definition: Some(class),
                source,
                line: block.header.line,
                written: block
                    .fields
                    .iter()
                    .map(|line| (line.name.text.as_str(), line.value.text.as_str(), line.line.line))
                    .collect(),
                block,
            })
            .collect();
        of_class.sort_by(|a, b| natural_cmp(a.id, b.id));
        entries.extend(of_class);
    }
    let mut ranks: Vec<Entry<'a>> = blocks()
        .filter(|(_, block)| schema.is_rank_block(&block.class.text))
        .map(|(source, block)| Entry {
            class: &block.class.text,
            id: &block.id.text,
            definition: None,
            source,
            line: block.header.line,
            written: block
                .fields
                .iter()
                .flat_map(|line| {
                    line.value
                        .text
                        .split(' ')
                        .filter(|id| !id.is_empty())
                        .map(move |id| (line.name.text.as_str(), id, line.line.line))
                })
                .collect(),
            block,
        })
        .collect();
    ranks.sort_by(|a, b| natural_cmp(a.id, b.id));
    entries.extend(ranks);
    entries
}

/// Order with numbers by their value: `R-2` before `R-10`. Runs of digits compare as numbers (of any length), the rest as text.
fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (left, right) = (runs(a), runs(b));
    for (x, y) in left.iter().zip(&right) {
        let both_numbers =
            x.starts_with(|c: char| c.is_ascii_digit()) && y.starts_with(|c: char| c.is_ascii_digit());
        let order = if both_numbers {
            let (x, y) = (x.trim_start_matches('0'), y.trim_start_matches('0'));
            x.len().cmp(&y.len()).then_with(|| x.cmp(y))
        } else {
            x.cmp(y)
        };
        if order != Ordering::Equal {
            return order;
        }
    }
    left.len().cmp(&right.len()).then_with(|| a.cmp(b))
}

/// The maximal runs of ASCII digits and of other characters of a text.
fn runs(text: &str) -> Vec<&str> {
    let mut runs = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        let next_differs = chars
            .peek()
            .is_none_or(|(_, next)| next.is_ascii_digit() != c.is_ascii_digit());
        if next_differs {
            runs.push(&text[start..at + c.len_utf8()]);
            start = at + c.len_utf8();
        }
    }
    runs
}

/// The pairs that the hash covers. Of a class item: the fields not marked `unhashed`, in the order the class declares them; the
/// values of a reference field sorted by their bytes, the values of a text field in the order written. Of a rank item: the
/// `[tier, id]` pairs in tier order, the ids of each tier sorted by their bytes.
fn hashed<'a>(schema: &Schema, entry: &Entry<'a>) -> Vec<(&'a str, &'a str)> {
    let mut pairs: Vec<(&str, &str)> = entry
        .written
        .iter()
        .map(|(name, value, _)| (*name, *value))
        .collect();
    let Some(class) = entry.definition else {
        for tier in pairs.chunk_by_mut(|a, b| a.0 == b.0) {
            tier.sort_by_key(|(_, id)| *id);
        }
        return pairs;
    };
    pairs.retain(|(name, _)| !class.field(name).is_some_and(|field| field.unhashed));
    let place = |name: &str| {
        class
            .fields
            .iter()
            .position(|field| field.name.text == name)
            .unwrap_or(usize::MAX)
    };
    let is_reference = |name: &str| {
        class
            .field(name)
            .and_then(|field| schema.kind_of(&field.ty.text))
            .is_some_and(|kind| matches!(kind, TypeKind::Class(_)))
    };
    pairs.sort_by_key(|(name, value)| (place(name), is_reference(name).then_some(*value)));
    pairs
}

/// `class NUL id NUL`, then `name TAB value NEWLINE` for each hashed field.
fn item_hash(schema: &Schema, entry: &Entry<'_>) -> String {
    let mut bytes = Vec::new();
    for part in [entry.class, entry.id] {
        bytes.extend_from_slice(part.as_bytes());
        bytes.push(0);
    }
    for (name, value) in hashed(schema, entry) {
        bytes.extend_from_slice(format!("{name}\t{value}\n").as_bytes());
    }
    h2(&bytes)
}

/// The schema hash and a newline, then `class NUL id NUL hash NEWLINE` for each item in output order.
fn digest(schema_hash: &str, entries: &[Entry<'_>], hashes: &[String]) -> String {
    let mut bytes = format!("{schema_hash}\n").into_bytes();
    for (entry, hash) in entries.iter().zip(hashes) {
        for part in [entry.class, entry.id] {
            bytes.extend_from_slice(part.as_bytes());
            bytes.push(0);
        }
        bytes.extend_from_slice(hash.as_bytes());
        bytes.push(b'\n');
    }
    h2(&bytes)
}

/// One item: its class, id, qualified id, hash, fields in the order written and what the tool derived.
fn item(schema: &Schema, files: &[DataFile], entry: &Entry<'_>, hash: &str, spec: &str) -> Value {
    json!({
        "class": entry.class,
        "id": entry.id,
        "qid": format!("{spec}:{}:{}", entry.class, entry.id),
        "hash": hash,
        "fields": entry.written.iter().map(|(name, value, _)| json!([name, value])).collect::<Vec<_>>(),
        "derived": derived(schema, files, entry),
    })
}

/// What the tool computes from the files: for a requirement, the sentence and its word count, the priority and the scenarios that
/// verify it. Nothing here comes from a model.
fn derived(schema: &Schema, files: &[DataFile], entry: &Entry<'_>) -> Value {
    let mut derived = Map::new();
    if entry.class == "Requirement" && entry.definition.is_some() {
        if let Some(sentence) = show::requirement_sentence(schema, files, entry.block) {
            derived.insert("words".to_string(), json!(sentence.split_whitespace().count()));
            derived.insert("sentence".to_string(), json!(sentence));
        }
        if let Some(priority) = show::priority(schema, files, entry.block) {
            derived.insert(
                "priority".to_string(),
                json!({ "state": priority.state(), "tier": priority.tier() }),
            );
        }
        if show::has_scenarios(schema) {
            let mut verified_by = show::verifiers(files, entry.id);
            verified_by.sort_by(|a, b| natural_cmp(a, b));
            derived.insert("verified_by".to_string(), json!(verified_by));
        }
    }
    Value::Object(derived)
}

/// One link for each reference value, in item order and then in the order written.
fn links(schema: &Schema, entries: &[Entry<'_>]) -> Vec<Value> {
    let mut links = Vec::new();
    for entry in entries {
        let Some(class) = entry.definition else {
            continue;
        };
        for (name, value, _) in &entry.written {
            let target = class.field(name).and_then(|field| schema.kind_of(&field.ty.text));
            if let Some(TypeKind::Class(target)) = target {
                links.push(json!({
                    "type": name,
                    "from": [entry.class, entry.id],
                    "to": [target.name.text, value],
                }));
            }
        }
    }
    links
}

/// Where an item is: the data file, the line of its header and the line of each field, in the order of `fields`.
fn at(entry: &Entry<'_>) -> Value {
    json!({
        "item": [entry.class, entry.id],
        "source": entry.source,
        "line": entry.line,
        "fields": entry.written.iter().map(|(_, _, line)| line).collect::<Vec<_>>(),
    })
}
