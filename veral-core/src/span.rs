//! Places in a file, and the words found at them.

/// A stretch of one line: its line number and column (both counted from 1) and its length, in characters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Span {
    pub line: usize,
    pub col: usize,
    pub len: usize,
}

/// A piece of text with the place it was read from.
#[derive(Clone, Debug)]
pub(crate) struct Word {
    pub text: String,
    pub span: Span,
}

/// A file read into lines, with the name it is shown under in messages.
pub(crate) struct SourceFile {
    pub name: String,
    pub lines: Vec<String>,
}

impl SourceFile {
    /// A file's lines. A byte order mark at the very start is skipped silently (SPEC.md O12).
    pub(crate) fn new(name: &str, text: &str) -> Self {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        Self {
            name: name.to_string(),
            lines: text.lines().map(str::to_string).collect(),
        }
    }
}
