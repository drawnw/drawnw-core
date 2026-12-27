//! Human-readable output in the style of rustc diagnostics.
//!
//! ```text
//! error[R-1]: "osaka" is not defined in areas[].id
//!   --> net.yaml:14:11
//!    |
//! 14 |     area: osaka
//!    |           ^^^^^
//! ```

use std::fmt::Write as _;

use unicode_width::UnicodeWidthChar;

use crate::diag::{Diagnostic, Report, Severity};
use crate::i18n::Lang;

#[derive(Clone, Copy, Debug, Default)]
pub struct Style {
    pub color: bool,
}

impl Style {
    fn paint(&self, code: &str, text: &str) -> String {
        if self.color {
            format!("\x1b[{code}m{text}\x1b[0m")
        } else {
            text.to_string()
        }
    }
}

/// Display width of the first `chars` characters of `line` (tabs count as 1).
fn width_of(line: &str, chars: usize) -> usize {
    line.chars()
        .take(chars)
        .map(|c| if c == '\t' { 1 } else { c.width().unwrap_or(0) })
        .sum()
}

/// Renders one diagnostic. `lines` are the source lines (BOM and `\r` removed).
fn diagnostic(
    out: &mut String,
    d: &Diagnostic,
    lines: &[&str],
    file: &str,
    lang: Lang,
    style: Style,
) {
    let (label, code) = match d.severity {
        Severity::Error => ("error", "1;31"),
        Severity::Warning => ("warning", "1;33"),
    };
    let _ = writeln!(
        out,
        "{}{}",
        style.paint(code, &format!("{label}[{}]", d.rule)),
        style.paint("1", &format!(": {}", d.message(lang)))
    );

    let Some(span) = d.span else {
        let _ = writeln!(out, "  {} {file}", style.paint("1;34", "-->"));
        return;
    };
    // Syntax errors at end of input point one line past the last one; show the last line
    // instead, in both the location and the snippet.
    let line_count = lines.len();
    let (line_no, start_col) = if span.start.line > line_count && line_count > 0 {
        (line_count, lines[line_count - 1].chars().count())
    } else {
        (span.start.line, span.start.column.saturating_sub(1))
    };
    let gutter = line_no.to_string().len();
    let pad = " ".repeat(gutter);
    let bar = style.paint("1;34", "|");
    let _ = writeln!(
        out,
        "{pad}{} {file}:{}:{}",
        style.paint("1;34", "-->"),
        line_no,
        start_col + 1
    );
    let Some(&text) = lines.get(line_no.saturating_sub(1)) else {
        return;
    };
    let end_col = if span.end.line == line_no && span.end.column > span.start.column {
        span.end.column - 1
    } else {
        text.chars().count()
    };
    let indent = width_of(text, start_col);
    let carets = (width_of(text, end_col).saturating_sub(indent)).max(1);
    let shown: String = text
        .chars()
        .map(|c| if c == '\t' { ' ' } else { c })
        .collect();

    let _ = writeln!(out, "{pad} {bar}");
    let _ = writeln!(
        out,
        "{} {bar} {shown}",
        style.paint("1;34", &line_no.to_string())
    );
    let _ = writeln!(
        out,
        "{pad} {bar} {}{}",
        " ".repeat(indent),
        style.paint(code, &"^".repeat(carets))
    );
    // A pointer is meaningless for YAML syntax errors.
    if !d.pointer.is_empty() || d.rule != crate::rule::YAML {
        let pointer = if d.pointer.is_empty() {
            "/"
        } else {
            &d.pointer
        };
        let _ = writeln!(out, "{pad} {} {pointer}", style.paint("1;34", "="));
    }
}

/// Splits at `\n`, `\r\n` and a lone `\r`, the line breaks the YAML parser counts.
/// Like `str::lines`, a final line break does not start an empty line.
fn split_lines(src: &str) -> Vec<&str> {
    let b = src.as_bytes();
    let (mut lines, mut start, mut i) = (Vec::new(), 0, 0);
    while i < b.len() {
        match b[i] {
            b'\n' | b'\r' => {
                lines.push(&src[start..i]);
                i += if b[i] == b'\r' && b.get(i + 1) == Some(&b'\n') {
                    2
                } else {
                    1
                };
                start = i;
            }
            _ => i += 1,
        }
    }
    if start < src.len() {
        lines.push(&src[start..]);
    }
    lines
}

/// Renders every diagnostic of `report`, separated by blank lines.
pub fn report(report: &Report, src: &str, file: &str, lang: Lang, style: Style) -> String {
    // Split once: rescanning the source per diagnostic is quadratic on large files.
    let lines = split_lines(crate::strip_bom(src));
    let mut out = String::new();
    for (i, d) in report.diagnostics.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        diagnostic(&mut out, d, &lines, file, lang, style);
    }
    out
}

/// One-line summary for a set of checked files.
pub fn summary(files: usize, errors: usize, warnings: usize, lang: Lang) -> String {
    match (lang, errors, warnings) {
        (Lang::Ja, 0, 0) => format!("{files} 個のファイルを検査しました: 問題はありません"),
        (Lang::Ja, e, 0) => format!("{files} 個のファイルを検査しました: {e} 件のエラー"),
        (Lang::Ja, e, w) => {
            format!("{files} 個のファイルを検査しました: {e} 件のエラー, {w} 件の警告")
        }
        (Lang::En, 0, 0) => format!("checked {files} file(s): no problems found"),
        (Lang::En, e, 0) => format!("checked {files} file(s): {e} error(s)"),
        (Lang::En, e, w) => format!("checked {files} file(s): {e} error(s), {w} warning(s)"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_every_kind_of_line_break() {
        assert_eq!(split_lines("a\nb\r\nc\rd\n"), ["a", "b", "c", "d"]);
        assert_eq!(split_lines("a\n\nb"), ["a", "", "b"]);
        assert!(split_lines("").is_empty());
    }

    #[test]
    fn location_matches_the_shown_line() {
        // Lone `\r` line breaks: the error is on line 2.
        let src = "drawnw: \"0.3.0\"\rnetwork: 1\r";
        let out = report(&crate::check(src), src, "f", Lang::En, Style::default());
        assert!(out.contains("--> f:2:10"), "{out}");
        assert!(out.contains("2 | network: 1"), "{out}");

        // A syntax error at end of input is shown on the last line.
        let src = "a: [1, 2\n";
        let out = report(&crate::check(src), src, "f", Lang::En, Style::default());
        let (header, shown) = (out.lines().nth(1).unwrap(), out.lines().nth(3).unwrap());
        let line = shown.split(" | ").next().unwrap().trim();
        assert!(header.contains(&format!("f:{line}:")), "{out}");
    }
}
