//! A fault as the user reads it: the name, the place, a plain sentence, the line with `^` marks under the fault, and the notes.
use crate::fault::Fault;
use crate::span::{SourceFile, Span};

/// How a tab is shown in a quoted line, so that the marks under it line up and the tab can be seen.
const TAB_SHOWN: char = '\u{2192}';

pub(crate) fn render(fault: &Fault, source: &SourceFile) -> String {
    let span = fault.span;
    let spans: Vec<Span> = std::iter::once(span).chain(fault.more.iter().copied()).collect();
    let width = spans
        .iter()
        .map(|each| each.line.to_string().len())
        .max()
        .unwrap_or(1);
    let mut lines = vec![
        format!("error: {}", fault.check.name()),
        format!("  {}:{}:{}", source.name, span.line, span.col),
        format!("  {}", fault.sentence),
        String::new(),
    ];
    for each in &spans {
        let shown = source
            .lines
            .get(each.line.saturating_sub(1))
            .map_or_else(String::new, |line| line.replace('\t', &TAB_SHOWN.to_string()));
        lines.push(format!("  {:>width$} | {shown}", each.line));
        lines.push(format!(
            "  {:width$} | {}{}",
            "",
            " ".repeat(each.col.saturating_sub(1)),
            "^".repeat(each.len.max(1))
        ));
    }
    if !fault.notes.is_empty() {
        lines.push(String::new());
        lines.extend(fault.notes.iter().map(|note| format!("  {note}")));
    }
    lines.join("\n")
}
