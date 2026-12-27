//! YAML loading for [drawnw](https://github.com/drawnw/spec) files.
//!
//! Reads a YAML document into a `serde_json::Value` using the YAML 1.2 core schema and
//! records where each value came from (JSON Pointer → source span).
//! This is the single YAML reader shared by checking and, later, editing, so every
//! drawnw tool interprets a file the same way. The crate performs no I/O.

mod comments;
mod error;
mod load;
mod span;

pub use error::{SyntaxError, SyntaxErrorKind};
pub use load::{escape, load, Loaded, SpanMap};
pub use span::{Pos, Span};

/// Strips a UTF-8 byte order mark. All positions refer to the text after stripping.
pub fn strip_bom(src: &str) -> &str {
    src.strip_prefix('\u{feff}').unwrap_or(src)
}

/// A document read with [`parse`].
#[derive(Debug)]
pub struct Parsed {
    pub value: serde_json::Value,
    pub spans: SpanMap,
    /// Whether the text contains at least one comment.
    pub has_comments: bool,
}

/// Reads a drawnw document for tools that work with its contents (such as editors).
///
/// Unlike checking, this does not validate against the schema: any well-formed YAML document
/// is returned. A leading byte order mark is ignored and positions refer to the text after it.
pub fn parse(src: &str) -> Result<Parsed, Vec<SyntaxError>> {
    let src = strip_bom(src);
    let (loaded, scalars) = load::load_with_scalars(src)?;
    Ok(Parsed {
        has_comments: comments::has_comments(src, &scalars),
        value: loaded.value,
        spans: loaded.spans,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn comments(src: &str) -> bool {
        parse(src)
            .unwrap_or_else(|e| panic!("{src:?} should parse: {e:?}"))
            .has_comments
    }

    #[test]
    fn detects_comments() {
        let cases = [
            ("no comments", "a: 1\nb: [x, y]\nc: {k: v}\n", false),
            ("empty document", "", false),
            ("whole-line comment", "# top\na: 1\n", true),
            (
                "indented whole-line comment",
                "a:\n  # inner\n  b: 1\n",
                true,
            ),
            ("comment after a value", "a: 1 # note\n", true),
            ("comment at the end of the file", "a: 1\n# end", true),
            ("comment-only document", "# only\n", true),
            ("# in a double-quoted scalar", "a: \"x # y\"\n", false),
            ("escaped quote before #", "a: \"x \\\" # y\"\n", false),
            ("# in a single-quoted scalar", "a: 'x # y'\n", false),
            ("doubled quote before #", "a: 'it''s # y'\n", false),
            ("comment after a quoted scalar", "a: \"x # y\" # c\n", true),
            ("comment after a single-quoted scalar", "a: 'x' # c\n", true),
            ("# inside a plain scalar", "a: url#frag\nb: a#b\n", false),
            ("# in a quoted key", "\"k # x\": 1\n", false),
            (
                "# in a literal block",
                "a: |\n  # not a comment\n  t\n",
                false,
            ),
            ("# in a folded block", "a: >\n  u # v\n", false),
            ("comment on a block header", "a: | # header\n  t\n", true),
            ("comment after a block", "a: |\n  t\n# after\n", true),
            ("comment in a flow sequence", "a: [1, # c\n  2]\n", true),
            (
                "comment in a flow mapping",
                "a: {k: v, # c\n  l: w}\n",
                true,
            ),
            ("# right after a plain scalar", "a: b#c # d\n", true),
            ("tab before #", "a: 1\t# c\n", true),
            ("byte order mark then comment", "\u{feff}# c\na: 1\n", true),
        ];
        for (name, src, expected) in cases {
            assert_eq!(comments(src), expected, "{name}: {src:?}");
        }
    }

    #[test]
    fn returns_the_value_without_schema_validation() {
        let p = parse("unknown: [1, 2]\n").unwrap();
        assert_eq!(p.value, json!({"unknown": [1, 2]}));
        assert!(p.spans.value("/unknown/1").is_some());
    }

    #[test]
    fn reports_yaml_errors() {
        let errs = parse("a: 1\na: 2\n").unwrap_err();
        assert!(matches!(errs[0].kind, SyntaxErrorKind::DuplicateKey { .. }));
    }

    #[test]
    fn positions_skip_the_byte_order_mark() {
        let p = parse("\u{feff}a: 1\n").unwrap();
        assert_eq!(
            p.spans.value("/a").unwrap().start,
            Pos { line: 1, column: 4 }
        );
    }
}
