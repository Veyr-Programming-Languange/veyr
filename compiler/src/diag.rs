//! Source spans and user-facing diagnostics.

use std::fmt::Write as _;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    pub fn join(self, other: Span) -> Span {
        Span {
            start: self.start.min(other.start),
            end: self.end.max(other.end),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Diagnostic {
    pub message: String,
    pub span: Span,
    pub notes: Vec<String>,
}

impl Diagnostic {
    pub fn error(message: impl Into<String>, span: Span) -> Self {
        Self {
            message: message.into(),
            span,
            notes: Vec::new(),
        }
    }

    pub fn with_note(mut self, note: impl Into<String>) -> Self {
        self.notes.push(note.into());
        self
    }
}

/// Maps a byte offset to a 0-based (line, column) pair, where the column is
/// counted in characters so multi-byte UTF-8 in string literals does not
/// produce misleading carets.
fn line_col(source: &str, offset: usize) -> (usize, usize) {
    let mut offset = offset.min(source.len());
    while !source.is_char_boundary(offset) {
        offset -= 1;
    }
    let before = &source[..offset];
    let line = before.bytes().filter(|b| *b == b'\n').count();
    let line_start = before.rfind('\n').map(|i| i + 1).unwrap_or(0);
    let col = before[line_start..].chars().count();
    (line, col)
}

fn line_bounds(source: &str, line: usize) -> (usize, usize) {
    let mut current = 0;
    let mut start = 0;
    for (i, b) in source.bytes().enumerate() {
        if b == b'\n' {
            if current == line {
                return (start, i);
            }
            current += 1;
            start = i + 1;
        }
    }
    (start, source.len())
}

/// Render all diagnostics with file, line/column, source line, and caret.
pub fn render(path: &str, source: &str, diagnostics: &[Diagnostic]) -> String {
    let mut out = String::new();
    for (idx, diag) in diagnostics.iter().enumerate() {
        if idx > 0 {
            out.push('\n');
        }
        let (line, col) = line_col(source, diag.span.start);
        let line_no = line + 1;
        let _ = writeln!(out, "error: {}", diag.message);
        let _ = writeln!(out, "  --> {}:{}:{}", path, line_no, col + 1);
        let (start, end) = line_bounds(source, line);
        let text = source[start..end].trim_end_matches('\r');
        let number = line_no.to_string();
        let gutter = " ".repeat(number.len());
        let _ = writeln!(out, "{} |", gutter);
        let _ = writeln!(out, "{} | {}", number, text);
        let mut span_start = diag.span.start.min(source.len());
        while !source.is_char_boundary(span_start) {
            span_start -= 1;
        }
        let mut span_end = diag.span.end.max(span_start).min(source.len());
        while span_end > span_start && !source.is_char_boundary(span_end) {
            span_end -= 1;
        }
        let width = source[span_start..span_end].chars().count().max(1);
        let caret_pad = " ".repeat(col);
        let caret = "^".repeat(width.min(text.chars().count().saturating_sub(col).max(1)));
        let _ = writeln!(out, "{} | {}{}", gutter, caret_pad, caret);
        for note in &diag.notes {
            let _ = writeln!(out, "{} = note: {}", gutter, note);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_line_and_caret() {
        let source = "fun main() {\n    let x = 1\n}\n";
        let span_start = source.find("1").unwrap();
        let diag = Diagnostic::error("expected `;`", Span::new(span_start, span_start + 1));
        let text = render("test.veyr", source, &[diag]);
        assert!(text.contains("--> test.veyr:2:13"), "{text}");
        assert!(text.contains("2 |     let x = 1"), "{text}");
        assert!(text.contains("^"), "{text}");
    }
}
