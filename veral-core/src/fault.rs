//! A fault found in a file: which check found it, where, and what to say about it.
use crate::span::Span;

/// The checks, each with the name the messages and the tests use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Check {
    UnknownField,
    UnknownTerm,
    BadId,
    RuleFailed,
    UnknownValue,
    MissingField,
    RepeatedField,
    UnknownClass,
    Syntax,
}

impl Check {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::UnknownField => "unknown-field",
            Self::UnknownTerm => "unknown-term",
            Self::BadId => "bad-id",
            Self::RuleFailed => "rule-failed",
            Self::UnknownValue => "unknown-value",
            Self::MissingField => "missing-field",
            Self::RepeatedField => "repeated-field",
            Self::UnknownClass => "unknown-class",
            Self::Syntax => "syntax",
        }
    }
}

/// One fault. `file` is the place of the file in the list the command was given (the schema is 0).
#[derive(Clone, Debug)]
pub(crate) struct Fault {
    pub check: Check,
    pub file: usize,
    pub span: Span,
    pub sentence: String,
    /// The lines under the marked line: what was expected, a list, a suggestion.
    pub notes: Vec<String>,
    /// The later lines of a value that continues over several lines (SPEC.md O13): each is quoted and marked too.
    pub more: Vec<Span>,
}

impl Fault {
    pub(crate) fn new(check: Check, file: usize, span: Span, sentence: impl Into<String>) -> Self {
        Self {
            check,
            file,
            span,
            sentence: sentence.into(),
            notes: Vec::new(),
            more: Vec::new(),
        }
    }

    /// The later lines of the marked value, when it continues over several lines.
    pub(crate) fn with_more(mut self, more: &[Span]) -> Self {
        self.more = more.to_vec();
        self
    }

    /// A line to print under the marked line.
    pub(crate) fn note(mut self, note: impl Into<String>) -> Self {
        self.notes.push(note.into());
        self
    }

    /// A line to print under the marked line, when there is one (a suggestion may have none).
    pub(crate) fn maybe_note(self, note: Option<String>) -> Self {
        match note {
            Some(note) => self.note(note),
            None => self,
        }
    }

    /// A syntax fault: a sentence and what the grammar expected.
    pub(crate) fn syntax(
        file: usize,
        span: Span,
        sentence: impl Into<String>,
        expected: impl Into<String>,
    ) -> Self {
        Self::new(Check::Syntax, file, span, sentence).note(format!("Expected: {}", expected.into()))
    }
}
