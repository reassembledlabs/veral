//! Two records of their own, neither a field of a Requirement: the approval record (R-131, R-132) and the `implements`
//! record (R-130).
//!
//! The binder reads an approval record and checks its shape; who writes it is not a binder requirement. The `implements`
//! record has its format here and nothing reads it before slice 8.

use crate::json;
use crate::refusal::Refusal;
use serde_json::json;

/// The record of one approval: the Requirement, its pin as approved, a Person and a time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApprovalRecord {
    /// The id of the Requirement.
    pub of: String,
    /// The pin of the Requirement as approved.
    pub pin: String,
    /// The id of the Person who approved.
    pub by: String,
    /// The time of the approval, as written.
    pub at: String,
}

impl ApprovalRecord {
    /// Reads an approval record; a record that lacks `of`, `pin`, `by` or `at` is a refusal (R-132).
    pub fn read(text: &str) -> Result<Self, Refusal> {
        let what = "approval record";
        let object = json::parse_object(text, what)?;
        Ok(Self {
            of: json::required_string(&object, "of", what)?,
            pin: json::required_string(&object, "pin", what)?,
            by: json::required_string(&object, "by", what)?,
            at: json::required_string(&object, "at", what)?,
        })
    }
}

/// A declared link from a Requirement to a function of a root's code. The function is text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImplementsRecord {
    /// The id of the Requirement.
    pub of: String,
    /// The id of the root.
    pub root: String,
    /// The function, as text.
    pub function: String,
}

impl ImplementsRecord {
    /// Reads an `implements` record; a record that lacks `of`, `root` or `function` is a refusal.
    pub fn read(text: &str) -> Result<Self, Refusal> {
        let what = "implements record";
        let object = json::parse_object(text, what)?;
        Ok(Self {
            of: json::required_string(&object, "of", what)?,
            root: json::required_string(&object, "root", what)?,
            function: json::required_string(&object, "function", what)?,
        })
    }

    /// The canonical text: sorted keys, one line, a final newline.
    #[must_use]
    pub fn to_text(&self) -> String {
        let value = json!({"of": self.of, "root": self.root, "function": self.function});
        format!("{}\n", json::canonical(&value))
    }
}
