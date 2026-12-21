//! The parser of a data file (SPEC.md section 3.2), one function for each production, named after it and quoting it. It stops at
//! the first syntax fault. The three kinds of line (0, 4 or 8 leading spaces) are read through a [`Cursor`].
use crate::fault::Fault;
use crate::lexer::{Cursor, Lexed, Line, LineKind, lex, split_word};
use crate::span::{SourceFile, Span, Word};

/// One field line: the name, the value (a continued value is joined with one space), the place of the line, and the places of
/// the later lines of a continued value.
pub(crate) struct FieldLine {
    pub name: Word,
    pub value: Word,
    pub line: Span,
    pub continued: Vec<Span>,
}

/// One block: an instance of a class.
pub(crate) struct Block {
    pub class: Word,
    pub id: Word,
    pub header: Span,
    pub fields: Vec<FieldLine>,
    /// False when the parser stopped inside the block, so that fields absent from it are not yet a fault.
    pub complete: bool,
}

/// A data file: its blocks, and its syntax faults: the parser's first one, if any, then the lexer's, if it stopped.
pub(crate) struct DataFile {
    pub file: usize,
    pub blocks: Vec<Block>,
    pub faults: Vec<Fault>,
}

/// Reads a data file: the blocks before the first syntax fault, and the syntax faults.
///
/// The lexer's fault is always reported. When the lexer stopped inside the last block (the faulty line does not start in
/// column 1 with text), that block is unfinished, and a field line at the end of the lines read whose value could only have
/// come from the line the lexer stopped at is not reported as having no value. A parser fault anywhere else is reported too.
pub(crate) fn load(file: usize, source: &SourceFile) -> DataFile {
    let Lexed {
        lines,
        fault,
        fault_opens_block,
    } = lex(file, source);
    let stopped_inside_block = fault.is_some() && !fault_opens_block;
    let mut blocks = Vec::new();
    let mut faults = Vec::new();
    if let Err(parse_fault) = data(file, &mut Cursor::new(&lines), &mut blocks, stopped_inside_block) {
        faults.push(parse_fault);
    }
    if let Some(lexer_fault) = fault {
        if stopped_inside_block {
            unfinish_last(&mut blocks);
        }
        faults.push(lexer_fault);
    }
    DataFile { file, blocks, faults }
}

fn unfinish_last(blocks: &mut [Block]) {
    if let Some(last) = blocks.last_mut() {
        last.complete = false;
    }
}

/// `Data ::= Block*`
///
/// `cut` says that the lexer stopped at the line after the last one read, inside the block (see `load`).
fn data(file: usize, cursor: &mut Cursor, blocks: &mut Vec<Block>, cut: bool) -> Result<(), Fault> {
    while let Some(line) = cursor.peek() {
        match line.kind {
            LineKind::Head => {
                cursor.next_line();
                block(file, line, cursor, blocks, cut)?;
            }
            LineKind::Field => {
                return Err(stray(file, line, "A field line needs a block header above it."));
            }
            LineKind::Continuation => {
                unfinish_last(blocks);
                return Err(stray(
                    file,
                    line,
                    "This line continues a field, but no field line is above it.",
                ));
            }
        }
    }
    Ok(())
}

fn stray(file: usize, line: &Line, sentence: &str) -> Fault {
    Fault::syntax(
        file,
        line.span(),
        sentence,
        "a block header such as `<Class> <id>`, then field lines under it.",
    )
}

/// `Block ::= Header NEWLINE ( Indent FieldLine )*`
///
/// `line` is the header line, already taken. A block the parser stops inside is kept, unfinished.
fn block(
    file: usize,
    line: &Line,
    cursor: &mut Cursor,
    blocks: &mut Vec<Block>,
    cut: bool,
) -> Result<(), Fault> {
    let mut block = header(file, line)?;
    while let Some(next) = cursor.peek().filter(|next| next.kind == LineKind::Field) {
        cursor.next_line();
        match field_line(file, next, cursor, cut) {
            Ok(Some(field_line)) => block.fields.push(field_line),
            Ok(None) => block.complete = false,
            Err(fault) => {
                block.complete = false;
                blocks.push(block);
                return Err(fault);
            }
        }
    }
    blocks.push(block);
    Ok(())
}

/// `Header ::= ClassName S+ Id`
fn header(file: usize, line: &Line) -> Result<Block, Fault> {
    let (class, rest) = split_word(&line.text);
    if rest.is_empty() {
        return Err(Fault::syntax(
            file,
            line.span(),
            "A block starts with a class name and an id.",
            "<Class> <id>, as in `Term requirement`.",
        ));
    }
    Ok(Block {
        class: class_name(line, class),
        id: id(file, line, rest)?,
        header: line.span(),
        fields: Vec::new(),
        complete: true,
    })
}

/// `ClassName ::= Word`
fn class_name(line: &Line, word: &str) -> Word {
    Word {
        text: word.to_string(),
        span: line.span_of_start(word.chars().count()),
    }
}

/// `Id ::= Word`: one word. A second word on the header line is a syntax fault that names it.
fn id(file: usize, line: &Line, rest: &str) -> Result<Word, Fault> {
    let (word, extra) = split_word(rest);
    if !extra.is_empty() {
        let (second, _) = split_word(extra);
        return Err(Fault::syntax(
            file,
            line.span_at(line.col_of_suffix(extra), second.chars().count()),
            format!("`{second}` is a second word on a header line; an id is one word."),
            "<Class> <id>, with the id as one word.",
        ));
    }
    Ok(Word {
        text: word.to_string(),
        span: line.span_of_suffix(word),
    })
}

/// ```text
/// FieldLine ::= FieldName S+ Text NEWLINE Continuation?
///             | FieldName NEWLINE Continuation
/// ```
/// The value is the text of the line and the texts of the continuation, empty ones left out, joined with one space.
///
/// `Ok(None)`: the field has no value, but it is the last line read and the lexer stopped at the next one (`cut`), so the value
/// may have been there: the lexer's fault is reported, and this one is not.
fn field_line(file: usize, line: &Line, cursor: &mut Cursor, cut: bool) -> Result<Option<FieldLine>, Fault> {
    let (name_text, rest) = split_word(&line.text);
    let name = field_name(line, name_text);
    let first = text(line, rest);
    let parts: Vec<Word> = std::iter::once(first)
        .chain(continuation(cursor))
        .filter(|part| !part.text.is_empty())
        .collect();
    let Some((start, later)) = parts.split_first() else {
        if cut && cursor.peek().is_none() {
            return Ok(None);
        }
        return Err(Fault::syntax(
            file,
            name.span,
            format!("The field `{}` has no value.", name.text),
            "a value after the field name, on the same line or on the lines indented under it.",
        ));
    };
    let joined: Vec<&str> = parts.iter().map(|part| part.text.as_str()).collect();
    Ok(Some(FieldLine {
        name,
        value: Word {
            text: joined.join(" "),
            span: start.span,
        },
        line: line.span(),
        continued: later.iter().map(|part| part.span).collect(),
    }))
}

/// `FieldName ::= Word`
fn field_name(line: &Line, word: &str) -> Word {
    Word {
        text: word.to_string(),
        span: line.span_of_start(word.chars().count()),
    }
}

/// `Text ::= ( Char - S ) Char*`: the rest of the line, which starts at a non-space (empty when there is none, which
/// `field_line` decides on).
fn text(line: &Line, rest: &str) -> Word {
    Word {
        text: rest.to_string(),
        span: line.span_of_suffix(rest),
    }
}

/// `Continuation ::= ( Indent Indent ContinuationLine )+`
///
/// A continuation line starts with exactly 8 spaces; the texts come out in the order of the lines.
fn continuation(cursor: &mut Cursor) -> Vec<Word> {
    let mut lines = Vec::new();
    while let Some(next) = cursor.peek().filter(|next| next.kind == LineKind::Continuation) {
        cursor.next_line();
        lines.push(continuation_line(next));
    }
    lines
}

/// `ContinuationLine ::= Text NEWLINE`
fn continuation_line(line: &Line) -> Word {
    text(line, &line.text)
}
