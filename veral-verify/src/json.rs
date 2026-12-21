//! Reading JSON with shape checks, and writing it in one canonical form (sorted keys, no extra white space).

use crate::refusal::Refusal;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::fmt::Write;

/// The text as one JSON object.
pub fn parse_object(text: &str, what: &str) -> Result<Map<String, Value>, Refusal> {
    match serde_json::from_str::<Value>(text) {
        Ok(Value::Object(map)) => Ok(map),
        Ok(_) => Err(Refusal::new(format!("{what}: it is not a JSON object"))),
        Err(error) => Err(Refusal::new(format!("{what}: it is not valid JSON ({error})"))),
    }
}

/// The value of a field that must be there.
pub fn required<'a>(object: &'a Map<String, Value>, name: &str, what: &str) -> Result<&'a Value, Refusal> {
    object
        .get(name)
        .ok_or_else(|| Refusal::new(format!("{what}: it lacks the field `{name}`")))
}

/// The text of a string field that must be there and must not be empty.
pub fn required_string(object: &Map<String, Value>, name: &str, what: &str) -> Result<String, Refusal> {
    match required(object, name, what)? {
        Value::String(text) if !text.is_empty() => Ok(text.clone()),
        Value::String(_) => Err(Refusal::new(format!("{what}: the field `{name}` is empty"))),
        _ => Err(Refusal::new(format!(
            "{what}: the field `{name}` is not a string"
        ))),
    }
}

/// The text of a string field that may be absent; present, it must be a string.
pub fn optional_string(
    object: &Map<String, Value>,
    name: &str,
    what: &str,
) -> Result<Option<String>, Refusal> {
    match object.get(name) {
        None => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.clone())),
        Some(_) => Err(Refusal::new(format!(
            "{what}: the field `{name}` is not a string"
        ))),
    }
}

/// The map of an object field that must be there.
pub fn required_object<'a>(
    object: &'a Map<String, Value>,
    name: &str,
    what: &str,
) -> Result<&'a Map<String, Value>, Refusal> {
    match required(object, name, what)? {
        Value::Object(map) => Ok(map),
        _ => Err(Refusal::new(format!(
            "{what}: the field `{name}` is not an object"
        ))),
    }
}

/// The list of an array field that must be there.
pub fn required_array<'a>(
    object: &'a Map<String, Value>,
    name: &str,
    what: &str,
) -> Result<&'a Vec<Value>, Refusal> {
    match required(object, name, what)? {
        Value::Array(list) => Ok(list),
        _ => Err(Refusal::new(format!("{what}: the field `{name}` is not a list"))),
    }
}

/// The strings of a list of strings.
pub fn strings(list: &[Value], name: &str, what: &str) -> Result<Vec<String>, Refusal> {
    list.iter()
        .map(|value| match value {
            Value::String(text) if !text.is_empty() => Ok(text.clone()),
            _ => Err(Refusal::new(format!(
                "{what}: the list `{name}` holds something that is not a string"
            ))),
        })
        .collect()
}

/// The pairs of an object whose values are all strings.
pub fn string_map(
    object: &Map<String, Value>,
    name: &str,
    what: &str,
) -> Result<BTreeMap<String, String>, Refusal> {
    object
        .iter()
        .map(|(key, value)| match value {
            Value::String(text) => Ok((key.clone(), text.clone())),
            _ => Err(Refusal::new(format!(
                "{what}: the object `{name}` holds a value that is not a string"
            ))),
        })
        .collect()
}

/// The value as compact JSON with the keys of every object sorted by their bytes, whatever the order in the value.
#[must_use]
pub fn canonical(value: &Value) -> String {
    let mut text = String::new();
    write_canonical(value, &mut text);
    text
}

fn write_canonical(value: &Value, text: &mut String) {
    match value {
        Value::Object(map) => {
            let mut entries: Vec<(&String, &Value)> = map.iter().collect();
            entries.sort_by(|left, right| left.0.as_bytes().cmp(right.0.as_bytes()));
            text.push('{');
            for (index, (key, each)) in entries.into_iter().enumerate() {
                if index > 0 {
                    text.push(',');
                }
                let _ = write!(text, "{}:", Value::String(key.clone()));
                write_canonical(each, text);
            }
            text.push('}');
        }
        Value::Array(list) => {
            text.push('[');
            for (index, each) in list.iter().enumerate() {
                if index > 0 {
                    text.push(',');
                }
                write_canonical(each, text);
            }
            text.push(']');
        }
        other => {
            let _ = write!(text, "{other}");
        }
    }
}

/// The map as a JSON object value.
#[must_use]
pub fn object_of(pairs: &BTreeMap<String, String>) -> Value {
    Value::Object(
        pairs
            .iter()
            .map(|(key, value)| (key.clone(), Value::String(value.clone())))
            .collect(),
    )
}
