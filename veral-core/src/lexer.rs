//! The lexer (SPEC.md section 2.2): a file becomes its lines, each of one of three literal kinds (0, 4 or 8 leading spaces) and
//! with its place. Empty lines are dropped. A whitespace character other than the space (a tab, a no-break space, ...), or any
//! other number of leading spaces, is a syntax fault, and the lexer stops there. A whole-line comment (`#` first, at depth 0 or 4)
//! is dropped like an empty line. There is no indentation stack: the parsers read
//! the lines through a [`Cursor`].
use crate::fault::Fault;
use crate::span::{SourceFile, Span};

/// The three kinds of line, by their leading spaces (SPEC.md `Indent`): 0, 4 or 8.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LineKind {
    /// 0 spaces: a block header or a schema declaration.
    Head,
    /// 4 spaces: a field line (of the data or of a class).
    Field,
    /// 8 spaces: a continuation line of a value.
    Continuation,
}

/// One non-empty line, without its indent and without trailing spaces.
pub(crate) struct Line {
    pub number: usize,
    pub kind: LineKind,
    /// The column where the text starts.
    pub col: usize,
    pub text: String,
}

impl Line {
    /// The span of the whole text of the line.
    pub(crate) fn span(&self) -> Span {
        Span {
            line: self.number,
            col: self.col,
            len: self.text.chars().count(),
        }
    }

    /// The column of `suffix`, which must be the end of this line's text.
    pub(crate) fn col_of_suffix(&self, suffix: &str) -> usize {
        debug_assert!(
            self.text.ends_with(suffix),
            "`{suffix}` is not the end of `{}`",
            self.text
        );
        self.col + self.text.chars().count() - suffix.chars().count()
    }

    /// The span of `len` characters starting at `col` on this line.
    pub(crate) fn span_at(&self, col: usize, len: usize) -> Span {
        Span {
            line: self.number,
            col,
            len,
        }
    }

    /// The span of `suffix`, which must be the end of this line's text.
    pub(crate) fn span_of_suffix(&self, suffix: &str) -> Span {
        self.span_at(self.col_of_suffix(suffix), suffix.chars().count())
    }

    /// The span of the first `len` characters of the text.
    pub(crate) fn span_of_start(&self, len: usize) -> Span {
        self.span_at(self.col, len)
    }

    /// The place just after the text, for a fault that is about what is missing.
    pub(crate) fn span_after(&self) -> Span {
        self.span_at(self.col + self.text.chars().count(), 1)
    }
}

/// The lines before the first fault of the lexer, and that fault if there is one.
pub(crate) struct Lexed {
    pub lines: Vec<Line>,
    pub fault: Option<Fault>,
    /// True when the faulty line starts in column 1 with text, so it opens a block and the block before it is finished.
    pub fault_opens_block: bool,
}

/// Where a parser is in the lines of a file.
pub(crate) struct Cursor<'a> {
    lines: &'a [Line],
    at: usize,
}

impl<'a> Cursor<'a> {
    pub(crate) fn new(lines: &'a [Line]) -> Self {
        Self { lines, at: 0 }
    }

    /// The next line, not taken.
    pub(crate) fn peek(&self) -> Option<&'a Line> {
        self.lines.get(self.at)
    }

    /// The next line, taken.
    pub(crate) fn next_line(&mut self) -> Option<&'a Line> {
        let line = self.lines.get(self.at);
        self.at += 1;
        line
    }
}

/// A character that is white space but is not the space (SPEC.md `OtherWs`).
fn is_other_whitespace(c: char) -> bool {
    c.is_whitespace() && c != ' '
}

pub(crate) fn lex(file: usize, source: &SourceFile) -> Lexed {
    let mut lines = Vec::new();
    for (index, raw) in source.lines.iter().enumerate() {
        let number = index + 1;
        if let Some((position, found)) = raw.chars().enumerate().find(|(_, c)| is_other_whitespace(*c)) {
            let span = Span {
                line: number,
                col: position + 1,
                len: 1,
            };
            return Lexed {
                lines,
                fault: Some(whitespace_fault(file, span, found)),
                fault_opens_block: raw.chars().next().is_some_and(|c| !c.is_whitespace()),
            };
        }
        let text = raw.trim_end_matches(' ');
        if text.is_empty() {
            continue;
        }
        let spaces = text.chars().take_while(|c| *c == ' ').count();
        let Some(kind) = indent(spaces) else {
            let span = Span {
                line: number,
                col: 1,
                len: spaces,
            };
            let sentence = format!("The indent is {spaces} spaces; a line starts with 0, 4 or 8 spaces.");
            return Lexed {
                lines,
                fault: Some(Fault::syntax(
                    file,
                    span,
                    sentence,
                    "0 spaces for a block header or a declaration, 4 for a field line, 8 for a continuation line.",
                )),
                fault_opens_block: false,
            };
        };
        let content = text.trim_start_matches(' ');
        if comment(kind, content) {
            continue;
        }
        lines.push(Line {
            number,
            kind,
            col: spaces + 1,
            text: content.to_string(),
        });
    }
    Lexed {
        lines,
        fault: None,
        fault_opens_block: false,
    }
}

/// `Comment ::= Indent? '#' Char*`: a whole line, at depth 0 or 4, whose first character that is not a space is `#`. It is dropped
/// before the parsers see the lines. At depth 8 the `#` is the start of a continuation, so it is text (SPEC.md 2.2).
fn comment(kind: LineKind, content: &str) -> bool {
    kind != LineKind::Continuation && content.starts_with('#')
}

/// `Indent ::= S S S S`: a field line has one `Indent` and a continuation line two, so the leading spaces of a line are 0, 4 or 8.
fn indent(spaces: usize) -> Option<LineKind> {
    match spaces {
        0 => Some(LineKind::Head),
        4 => Some(LineKind::Field),
        8 => Some(LineKind::Continuation),
        _ => None,
    }
}

/// The fault for a whitespace character that is not the space: the tab keeps its own words.
fn whitespace_fault(file: usize, span: Span, found: char) -> Fault {
    if found == '\t' {
        return Fault::syntax(
            file,
            span,
            "A tab is not allowed; indent with spaces.",
            indent_rule(),
        );
    }
    let sentence = format!(
        "The character U+{:04X} is not allowed; only the space separates.",
        u32::from(found)
    );
    Fault::syntax(
        file,
        span,
        sentence,
        "spaces only: a space separates words, and a line starts with 0, 4 or 8 spaces.",
    )
}

fn indent_rule() -> &'static str {
    "a line starts with 0, 4 or 8 spaces, and no tab is used."
}

/// The first word of a text (up to a space) and what follows it with its leading spaces removed.
pub(crate) fn split_word(text: &str) -> (&str, &str) {
    match text.split_once(' ') {
        Some((word, rest)) => (word, rest.trim_start_matches(' ')),
        None => (text, ""),
    }
}

/// Whether the text is a name: a letter, then letters, digits and underscores.
pub(crate) fn is_name(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}
