//! YAML loading with source positions.
//!
//! Builds a `serde_json::Value` (for JSON Schema validation) together with a map
//! from JSON Pointer to source span. Scalars are resolved with the YAML 1.2 core schema.
//! Unlike most YAML loaders, duplicate keys, multiple documents, anchors and aliases
//! are rejected (drawnw files do not use anchors or aliases: spec ADR-0006).

use std::borrow::Cow;
use std::collections::HashMap;

use saphyr_parser::{Event, Parser, ScalarStyle, ScanError, Span as YSpan, StrInput, Tag};
use serde_json::{Map, Number, Value};

use crate::error::{SyntaxError, SyntaxErrorKind as K};
use crate::span::{Pos, Span};

/// JSON Pointer → source span.
#[derive(Debug, Default)]
pub struct SpanMap {
    values: HashMap<String, Span>,
    keys: HashMap<String, Span>,
}

impl SpanMap {
    /// Span of the value at `ptr`, or of the closest ancestor that has one.
    pub fn value(&self, ptr: &str) -> Option<Span> {
        let mut p = ptr;
        loop {
            if let Some(s) = self.values.get(p) {
                return Some(*s);
            }
            p = &p[..p.rfind('/')?];
        }
    }

    /// Span of the mapping key whose value is at `ptr` (falls back to the value span).
    pub fn key(&self, ptr: &str) -> Option<Span> {
        self.keys.get(ptr).copied().or_else(|| self.value(ptr))
    }
}

pub struct Loaded {
    pub value: Value,
    pub spans: SpanMap,
}

/// Escapes one JSON Pointer reference token (RFC 6901).
pub fn escape(token: &str) -> Cow<'_, str> {
    if token.contains(['~', '/']) {
        Cow::Owned(token.replace('~', "~0").replace('/', "~1"))
    } else {
        Cow::Borrowed(token)
    }
}

fn conv_span(s: YSpan) -> Span {
    Span {
        start: Pos {
            line: s.start.line(),
            column: s.start.col() + 1,
        },
        end: Pos {
            line: s.end.line(),
            column: s.end.col() + 1,
        },
    }
}

fn scan_error(e: &ScanError) -> SyntaxError {
    let m = e.marker();
    let pos = Pos {
        line: m.line(),
        column: m.col() + 1,
    };
    SyntaxError {
        kind: K::Syntax {
            info: e.info().to_string(),
        },
        pointer: String::new(),
        span: Some(Span {
            start: pos,
            end: pos,
        }),
    }
}

fn err_at(span: YSpan, ptr: &str, kind: K) -> SyntaxError {
    SyntaxError {
        kind,
        pointer: ptr.to_string(),
        span: Some(conv_span(span)),
    }
}

/// Loads a single-document YAML string.
pub fn load(src: &str) -> Result<Loaded, Vec<SyntaxError>> {
    load_with_scalars(src).map(|(loaded, _)| loaded)
}

/// Like [`load`], but also returns where every scalar (keys included) is written.
pub(crate) fn load_with_scalars(src: &str) -> Result<(Loaded, Vec<ScalarRange>), Vec<SyntaxError>> {
    let mut b = Builder {
        parser: Parser::new_from_str(src),
        spans: SpanMap::default(),
        scalars: Vec::new(),
        errors: Vec::new(),
    };
    match b.document() {
        Ok(value) if b.errors.is_empty() => Ok((
            Loaded {
                value,
                spans: b.spans,
            },
            b.scalars,
        )),
        Ok(_) => Err(b.errors),
        Err(fatal) => {
            b.errors.push(*fatal);
            Err(b.errors)
        }
    }
}

/// Where a scalar is written, as character indices into the source, as reported by the parser.
///
/// For quoted scalars the parser's end may extend past the closing quote (over trailing
/// whitespace and comments), so only `start` is reliable for them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ScalarRange {
    pub start: usize,
    pub end: usize,
    pub style: ScalarStyle,
}

struct Builder<'a> {
    parser: Parser<'a, StrInput<'a>>,
    spans: SpanMap,
    /// Every scalar event seen, keys and discarded nodes included.
    scalars: Vec<ScalarRange>,
    /// Non-fatal errors; loading continues so that several can be reported at once.
    errors: Vec<SyntaxError>,
}

type Fatal = Box<SyntaxError>;

impl<'a> Builder<'a> {
    fn next(&mut self) -> Result<(Event<'a>, YSpan), Fatal> {
        match self.parser.next_event() {
            Some(Ok(ev)) => {
                if let (Event::Scalar(_, style, ..), span) = &ev {
                    self.scalars.push(ScalarRange {
                        start: span.start.index(),
                        end: span.end.index(),
                        style: *style,
                    });
                }
                Ok(ev)
            }
            Some(Err(e)) => Err(Box::new(scan_error(&e))),
            None => Err(Box::new(SyntaxError {
                kind: K::Syntax {
                    info: "unexpected end of input".into(),
                },
                pointer: String::new(),
                span: None,
            })),
        }
    }

    fn document(&mut self) -> Result<Value, Fatal> {
        // StreamStart
        self.next()?;
        let (ev, span) = self.next()?;
        let value = match ev {
            Event::StreamEnd => {
                // Empty file: treat as `null` so that the schema reports the missing fields.
                self.spans.values.insert(String::new(), conv_span(span));
                return Ok(Value::Null);
            }
            Event::DocumentStart(_) => {
                let (ev, span) = self.next()?;
                self.node(ev, span, String::new())?
            }
            _ => unreachable!("parser always emits DocumentStart after StreamStart"),
        };
        // DocumentEnd
        self.next()?;
        let (ev, span) = self.next()?;
        if let Event::DocumentStart(_) = ev {
            return Err(Box::new(err_at(span, "", K::MultipleDocuments)));
        }
        Ok(value)
    }

    fn node(&mut self, ev: Event<'a>, span: YSpan, ptr: String) -> Result<Value, Fatal> {
        let (value, anchor, full_span) = match ev {
            Event::Scalar(text, style, anchor, tag) => {
                let v = match resolve_scalar(&text, style, tag.as_deref()) {
                    Ok(v) => v,
                    Err(kind) => {
                        self.errors.push(err_at(span, &ptr, kind));
                        Value::Null
                    }
                };
                (v, anchor, span)
            }
            Event::SequenceStart(anchor, tag) => {
                self.check_collection_tag(tag.as_deref(), "seq", span, &ptr);
                let mut items = Vec::new();
                let end = loop {
                    let (ev, s) = self.next()?;
                    if let Event::SequenceEnd = ev {
                        break s;
                    }
                    let child = format!("{ptr}/{}", items.len());
                    items.push(self.node(ev, s, child)?);
                };
                (Value::Array(items), anchor, YSpan::new(span.start, end.end))
            }
            Event::MappingStart(anchor, tag) => {
                self.check_collection_tag(tag.as_deref(), "map", span, &ptr);
                let mut map = Map::new();
                let end = loop {
                    let (kev, kspan) = self.next()?;
                    let key = match kev {
                        Event::MappingEnd => break kspan,
                        Event::Scalar(text, style, anchor, tag) => {
                            if anchor != 0 {
                                self.errors.push(err_at(kspan, &ptr, K::Anchor));
                            }
                            // The key name is the text as written; a tag is only checked.
                            if tag.is_some() {
                                if let Err(kind) = resolve_scalar(&text, style, tag.as_deref()) {
                                    self.errors.push(err_at(kspan, &ptr, kind));
                                }
                            }
                            Some(text.into_owned())
                        }
                        Event::Alias(_) => {
                            self.errors.push(err_at(kspan, &ptr, K::Anchor));
                            None
                        }
                        other => {
                            // Parse and discard the complex key so the event stream stays in sync.
                            self.node(other, kspan, format!("{ptr}/?"))?;
                            self.errors.push(err_at(kspan, &ptr, K::NonScalarKey));
                            None
                        }
                    };
                    let (vev, vspan) = self.next()?;
                    let Some(key) = key else {
                        self.node(vev, vspan, format!("{ptr}/?"))?;
                        continue;
                    };
                    let child = format!("{ptr}/{}", escape(&key));
                    if map.contains_key(&key) {
                        let first_line = self.spans.keys.get(&child).map_or(0, |s| s.start.line);
                        self.errors.push(err_at(
                            kspan,
                            &child,
                            K::DuplicateKey {
                                key: key.clone(),
                                first_line,
                            },
                        ));
                        self.node(vev, vspan, format!("{ptr}/?"))?;
                        continue;
                    }
                    self.spans.keys.insert(child.clone(), conv_span(kspan));
                    let v = self.node(vev, vspan, child)?;
                    map.insert(key, v);
                };
                (Value::Object(map), anchor, YSpan::new(span.start, end.end))
            }
            Event::Alias(_) => {
                self.errors.push(err_at(span, &ptr, K::Anchor));
                (Value::Null, 0, span)
            }
            other => {
                return Err(Box::new(err_at(
                    span,
                    &ptr,
                    K::Syntax {
                        info: format!("unexpected event {other:?}"),
                    },
                )))
            }
        };
        if anchor != 0 {
            // The anchor's own span: where the node starts (`&name` is written there).
            self.errors.push(err_at(span, &ptr, K::Anchor));
        }
        self.spans.values.insert(ptr, conv_span(full_span));
        Ok(value)
    }

    fn check_collection_tag(&mut self, tag: Option<&Tag>, expected: &str, span: YSpan, ptr: &str) {
        if let Some(tag) = tag {
            if !(tag.is_yaml_core_schema() && tag.suffix == expected) {
                self.errors.push(err_at(
                    span,
                    ptr,
                    K::UnsupportedTag {
                        tag: tag.to_string(),
                    },
                ));
            }
        }
    }
}

/// Resolves a scalar according to the YAML 1.2 core schema.
fn resolve_scalar(text: &str, style: ScalarStyle, tag: Option<&Tag>) -> Result<Value, K> {
    if let Some(tag) = tag {
        // The non-specific tag `!` forces a string.
        if tag.handle == "!" && tag.suffix.is_empty() {
            return Ok(Value::String(text.to_string()));
        }
        if !tag.is_yaml_core_schema() {
            return Err(K::UnsupportedTag {
                tag: tag.to_string(),
            });
        }
        let mismatch = || K::TagMismatch {
            tag: tag.to_string(),
            text: text.to_string(),
        };
        return match tag.suffix.as_str() {
            "str" => Ok(Value::String(text.to_string())),
            "null" => resolve_plain(text)
                .filter(Value::is_null)
                .ok_or_else(mismatch),
            "bool" => resolve_plain(text)
                .filter(Value::is_boolean)
                .ok_or_else(mismatch),
            "int" => resolve_plain(text)
                .filter(|v| v.is_i64() || v.is_u64())
                .ok_or_else(mismatch),
            "float" => match resolve_plain(text) {
                Some(Value::Number(n)) => Ok(Value::Number(n)),
                _ => Err(mismatch()),
            },
            _ => Err(K::UnsupportedTag {
                tag: tag.to_string(),
            }),
        };
    }
    if style != ScalarStyle::Plain {
        return Ok(Value::String(text.to_string()));
    }
    if is_non_finite(text) {
        return Err(K::NonFiniteFloat {
            text: text.to_string(),
        });
    }
    Ok(resolve_plain(text).unwrap_or_else(|| Value::String(text.to_string())))
}

/// Returns `Some` if `text` is a null, bool, int or float in the core schema.
fn resolve_plain(text: &str) -> Option<Value> {
    match text {
        "" | "~" | "null" | "Null" | "NULL" => return Some(Value::Null),
        "true" | "True" | "TRUE" => return Some(Value::Bool(true)),
        "false" | "False" | "FALSE" => return Some(Value::Bool(false)),
        _ => {}
    }
    if let Some(hex) = text.strip_prefix("0x") {
        if !hex.is_empty() && hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return u64::from_str_radix(hex, 16).ok().map(Value::from);
        }
    }
    if let Some(oct) = text.strip_prefix("0o") {
        if !oct.is_empty() && oct.chars().all(|c| matches!(c, '0'..='7')) {
            return u64::from_str_radix(oct, 8).ok().map(Value::from);
        }
    }
    let unsigned = text.strip_prefix(['-', '+']).unwrap_or(text);
    if !unsigned.is_empty() && unsigned.bytes().all(|b| b.is_ascii_digit()) {
        let t = text.strip_prefix('+').unwrap_or(text);
        if let Ok(i) = t.parse::<i64>() {
            return Some(Value::from(i));
        }
        if let Ok(u) = t.parse::<u64>() {
            return Some(Value::from(u));
        }
        return t
            .parse::<f64>()
            .ok()
            .and_then(Number::from_f64)
            .map(Value::Number);
    }
    if is_core_float(unsigned) {
        return text
            .parse::<f64>()
            .ok()
            .and_then(Number::from_f64)
            .map(Value::Number);
    }
    None
}

/// `( \. [0-9]+ | [0-9]+ ( \. [0-9]* )? ) ( [eE] [-+]? [0-9]+ )?` (sign already stripped).
fn is_core_float(s: &str) -> bool {
    let b = s.as_bytes();
    let mut i = 0;
    let digits = |i: &mut usize| {
        let start = *i;
        while *i < b.len() && b[*i].is_ascii_digit() {
            *i += 1;
        }
        *i - start
    };
    let int_digits = digits(&mut i);
    let mut frac_digits = 0;
    if i < b.len() && b[i] == b'.' {
        i += 1;
        frac_digits = digits(&mut i);
    }
    if int_digits == 0 && frac_digits == 0 {
        return false;
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        i += 1;
        if i < b.len() && (b[i] == b'-' || b[i] == b'+') {
            i += 1;
        }
        if digits(&mut i) == 0 {
            return false;
        }
    }
    i == b.len()
}

fn is_non_finite(text: &str) -> bool {
    let t = text.strip_prefix(['-', '+']).unwrap_or(text);
    matches!(t, ".inf" | ".Inf" | ".INF") || matches!(text, ".nan" | ".NaN" | ".NAN")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn core_schema_scalars() {
        let l = load(
            "a: 0.1\nb: '0.1'\nc: 10\nd: ~\ne: true\nf: yes\ng: 0x1F\nh: 1e3\ni: -.5\nj: 1.2.3\n",
        )
        .unwrap();
        assert_eq!(
            l.value,
            json!({"a": 0.1, "b": "0.1", "c": 10, "d": null, "e": true, "f": "yes",
                   "g": 31, "h": 1000.0, "i": -0.5, "j": "1.2.3"})
        );
    }

    #[test]
    fn spans_are_recorded() {
        let l = load("devices:\n  - id: x\n    site: hq\n").unwrap();
        let s = l.spans.value("/devices/0/site").unwrap();
        assert_eq!(
            s.start,
            Pos {
                line: 3,
                column: 11
            }
        );
        let k = l.spans.key("/devices/0/site").unwrap();
        assert_eq!(k.start, Pos { line: 3, column: 5 });
        // Unknown pointers fall back to the closest ancestor.
        assert_eq!(
            l.spans.value("/devices/0/nope"),
            l.spans.value("/devices/0")
        );
    }

    #[test]
    fn duplicate_keys_are_rejected() {
        let errs = load("a: 1\nb: 2\na: 3\n").err().unwrap();
        assert_eq!(errs.len(), 1);
        assert!(matches!(errs[0].kind, K::DuplicateKey { ref key, first_line: 1 } if key == "a"));
        assert_eq!(errs[0].span.unwrap().start.line, 3);
    }

    #[test]
    fn multiple_documents_are_rejected() {
        let errs = load("a: 1\n---\nb: 2\n").err().unwrap();
        assert_eq!(errs[0].kind, K::MultipleDocuments);
    }

    fn anchor_errors(src: &str) -> Vec<SyntaxError> {
        let errs = load(src).err().expect("anchors and aliases are rejected");
        assert!(errs.iter().all(|e| e.kind == K::Anchor), "{errs:?}");
        errs
    }

    #[test]
    fn anchors_and_aliases_on_values_are_rejected() {
        // An anchor and an alias: both reported.
        let errs = anchor_errors("a: &x [1, 2]\nb: *x\n");
        assert_eq!(errs.len(), 2);
        assert_eq!(errs[0].pointer, "/a");
        assert_eq!(errs[0].span.unwrap().start.line, 1);
        assert_eq!(errs[1].pointer, "/b");
        assert_eq!(errs[1].span.unwrap().start.line, 2);
        // On a scalar and on a mapping.
        assert_eq!(anchor_errors("a: &x 1\n").len(), 1);
        assert_eq!(anchor_errors("a: &x {b: 1}\n").len(), 1);
    }

    #[test]
    fn anchors_without_aliases_are_rejected() {
        let errs = anchor_errors("devices:\n  - &d { id: x }\n");
        assert_eq!(errs.len(), 1);
        assert_eq!(errs[0].pointer, "/devices/0");
    }

    #[test]
    fn anchors_and_aliases_on_keys_are_rejected() {
        assert_eq!(anchor_errors("a: {&k id: 1}\n").len(), 1);
        // The anchor on the value of `a` and the alias used as a key.
        assert_eq!(anchor_errors("a: &k x\nb: {*k : 2}\n").len(), 2);
    }

    #[test]
    fn tags_on_keys_are_checked() {
        let errs = load("!foo a: 1\n").err().unwrap();
        assert!(matches!(errs[0].kind, K::UnsupportedTag { .. }));
        let errs = load("!!int a: 1\n").err().unwrap();
        assert!(matches!(errs[0].kind, K::TagMismatch { .. }));
        assert!(load("!!str a: 1\n").is_ok());
    }

    #[test]
    fn nested_aliases_are_not_expanded() {
        // "Billion laughs": nothing is expanded, so this is just a list of errors.
        let mut src = String::from("a0: &a0 [x, x]\n");
        for i in 1..=20 {
            src += &format!("a{i}: &a{i} [*a{p}, *a{p}]\n", p = i - 1);
        }
        assert_eq!(anchor_errors(&src).len(), 21 + 40);
    }

    #[test]
    fn syntax_error_has_position() {
        let errs = load("a: [1, 2\n").err().unwrap();
        assert!(matches!(errs[0].kind, K::Syntax { .. }));
        assert!(errs[0].span.is_some());
    }

    #[test]
    fn pointer_escaping() {
        let l = load("\"a/b\": {\"c~d\": 1}\n").unwrap();
        assert!(l.spans.values.contains_key("/a~1b/c~0d"));
    }
}
