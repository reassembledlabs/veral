//! Reading `spec.json`, the compiled form of a spec (`veral-spec/1`, hash scheme `h2`).
//!
//! The reader gates on two things only, the major version of `format` and `hash_scheme` (R-145, R-155). `produced_by`, the
//! digests and `format_minor` are never gated on (R-147, R-146): a missing or unknown `format_minor` is read, not refused.
//! The shape checks (R-148) name what the binder reads by name: the classes `Requirement` and `Scenario`, the `status` field
//! of a requirement and the `verifies` lines of a scenario; `waiver` is read when it is there.

use crate::hash::HASH_SCHEME;
use crate::json;
use crate::refusal::Refusal;
use serde_json::{Map, Value};

/// The start of the `format` field.
const FORMAT_PREFIX: &str = "veral-spec/";
/// The one major version of the format that this binder knows.
const KNOWN_MAJOR: u64 = 1;

/// One item of `spec.json`: a block of the spec with its hash and its fields in the order written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// The class name, such as `Requirement`.
    pub class: String,
    /// The id within the class.
    pub id: String,
    /// The item hash (`h2:` and 64 hex digits).
    pub hash: String,
    /// The `[name, value]` pairs in the order written.
    pub fields: Vec<(String, String)>,
}

impl Item {
    /// The values of every line of a field, in the order written.
    pub fn values<'a>(&'a self, name: &str) -> impl Iterator<Item = &'a str> + use<'a> {
        let name = name.to_string();
        self.fields
            .iter()
            .filter(move |(each, _)| *each == name)
            .map(|(_, value)| value.as_str())
    }

    /// The first value of a field.
    #[must_use]
    pub fn first(&self, name: &str) -> Option<&str> {
        self.values(name).next()
    }

    /// The pin: the first 12 hex digits of the item hash.
    #[must_use]
    pub fn pin(&self) -> String {
        let digits = self.hash.strip_prefix("h2:").unwrap_or(&self.hash);
        digits.chars().take(12).collect()
    }
}

/// A `spec.json` that passed the gate and the shape checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecJson {
    /// The id of the spec that the file is the compiled form of, when it names one.
    pub spec: Option<String>,
    /// The `format_minor` when the file has an integer one; never gated on.
    pub format_minor: Option<u64>,
    /// Every item, in the order of the file.
    pub items: Vec<Item>,
}

impl SpecJson {
    /// Reads `spec.json` text: gate, then shape.
    pub fn read(text: &str) -> Result<Self, Refusal> {
        let what = "spec.json";
        let (object, format_minor) = read_envelope(text, what)?;
        let items = read_items(&object, what)?;
        for class in ["Requirement", "Scenario"] {
            if !items.iter().any(|item| item.class == class) {
                return Err(Refusal::new(format!("{what}: it lacks the class `{class}`")));
            }
        }
        for item in &items {
            if item.class == "Requirement" && item.first("status").is_none() {
                return Err(Refusal::new(format!(
                    "{what}: the Requirement {} lacks the field `status`",
                    item.id
                )));
            }
            if item.class == "Scenario" && item.first("verifies").is_none() {
                return Err(Refusal::new(format!(
                    "{what}: the Scenario {} lacks the field `verifies`",
                    item.id
                )));
            }
        }
        let spec = object.get("spec").and_then(Value::as_str).map(str::to_string);
        Ok(Self {
            spec,
            format_minor,
            items,
        })
    }

    /// The item of a class and an id.
    #[must_use]
    pub fn item(&self, class: &str, id: &str) -> Option<&Item> {
        self.items
            .iter()
            .find(|item| item.class == class && item.id == id)
    }
}

/// Parses the text as the object of a veral-spec file and applies the gate: the major version of `format` and `hash_scheme`.
pub fn read_envelope(text: &str, what: &str) -> Result<(Map<String, Value>, Option<u64>), Refusal> {
    let object = json::parse_object(text, what)?;
    let format = json::required_string(&object, "format", what)?;
    let major = format
        .strip_prefix(FORMAT_PREFIX)
        .and_then(|rest| rest.parse::<u64>().ok());
    if major != Some(KNOWN_MAJOR) {
        return Err(Refusal::new(format!(
            "{what}: it has a format major that this binder does not know: `{format}`"
        )));
    }
    let scheme = json::required_string(&object, "hash_scheme", what)?;
    if scheme != HASH_SCHEME {
        return Err(Refusal::new(format!(
            "{what}: it has a hash_scheme that this binder does not know: `{scheme}`"
        )));
    }
    let format_minor = object.get("format_minor").and_then(Value::as_u64);
    Ok((object, format_minor))
}

/// The items of an emitted object, each checked for the fields the binder reads by name.
pub fn read_items(object: &Map<String, Value>, what: &str) -> Result<Vec<Item>, Refusal> {
    json::required_array(object, "items", what)?
        .iter()
        .map(|value| match value {
            Value::Object(item) => read_item(item, what),
            _ => Err(Refusal::new(format!(
                "{what}: an entry of `items` is not an object"
            ))),
        })
        .collect()
}

fn read_item(item: &Map<String, Value>, what: &str) -> Result<Item, Refusal> {
    let class = json::required_string(item, "class", what)?;
    let id = json::required_string(item, "id", what)?;
    let place = format!("{what}: the item {class} {id}");
    let hash = json::required_string(item, "hash", &place)?;
    let mut fields = Vec::new();
    for pair in json::required_array(item, "fields", &place)? {
        match pair {
            Value::Array(parts) if parts.len() == 2 => match (&parts[0], &parts[1]) {
                (Value::String(name), Value::String(value)) => fields.push((name.clone(), value.clone())),
                _ => {
                    return Err(Refusal::new(format!(
                        "{place}: a field pair does not hold two strings"
                    )));
                }
            },
            _ => {
                return Err(Refusal::new(format!(
                    "{place}: a field is not a [name, value] pair"
                )));
            }
        }
    }
    Ok(Item {
        class,
        id,
        hash,
        fields,
    })
}
