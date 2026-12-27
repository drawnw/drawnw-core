//! Where each node of a document is written, as character indices into the text.
//!
//! Built from the YAML parser's events, after `drawnw_syntax::load` has accepted the text
//! (so there are no anchors, aliases, tags on collections or duplicate keys to worry about).
//! The parser's own spans are not used as they are: a block collection ends where the next
//! token starts (after any comments), and a quoted scalar may run past its closing quote.
//! Each node's `end` here is where its own text ends.

use saphyr_parser::{Event, Parser, ScalarStyle};

#[derive(Debug)]
pub(crate) struct Node {
    /// First character of the node's own text. For an empty (null) scalar, the position right
    /// after its indicator (`:` or `-`), with `end == start`.
    pub start: usize,
    /// One past the last character of the node's own text.
    pub end: usize,
    pub kind: Kind,
}

#[derive(Debug)]
pub(crate) enum Kind {
    Scalar,
    Map { flow: bool, entries: Vec<Entry> },
    Seq { flow: bool, items: Vec<Item> },
}

#[derive(Debug)]
pub(crate) struct Entry {
    pub key: String,
    pub key_start: usize,
    /// The `:` after the key.
    pub colon: usize,
    pub value: Node,
}

#[derive(Debug)]
pub(crate) struct Item {
    /// The `-` of a block sequence item (`None` in a flow sequence).
    pub dash: Option<usize>,
    pub node: Node,
}

impl Node {
    pub fn is_flow(&self) -> bool {
        matches!(
            self.kind,
            Kind::Map { flow: true, .. } | Kind::Seq { flow: true, .. }
        )
    }
}

/// The document's root node, or `None` for an empty document.
pub(crate) fn build(chars: &[char]) -> Option<Node> {
    let src: String = chars.iter().collect();
    let mut b = Builder {
        parser: Parser::new_from_str(&src),
        chars,
    };
    // StreamStart, then DocumentStart or StreamEnd.
    b.next();
    match b.next() {
        (Event::DocumentStart(_), _) => {
            let (ev, start) = b.next();
            Some(b.node(ev, start))
        }
        _ => None,
    }
}

struct Builder<'a> {
    parser: Parser<'a, saphyr_parser::StrInput<'a>>,
    chars: &'a [char],
}

impl<'a> Builder<'a> {
    /// The next event and where it starts (end of a scalar is returned through `scalar_end`).
    fn next(&mut self) -> (Event<'a>, (usize, usize)) {
        match self.parser.next_event() {
            Some(Ok((ev, span))) => (ev, (span.start.index(), span.end.index())),
            // `load` accepted the text, so the parser cannot fail here.
            _ => unreachable!("the text was accepted by drawnw_syntax::load"),
        }
    }

    fn node(&mut self, ev: Event<'a>, (start, end): (usize, usize)) -> Node {
        match ev {
            Event::Scalar(_, style, ..) => Node {
                start,
                end: self.scalar_end(start, end, style),
                kind: Kind::Scalar,
            },
            Event::SequenceStart(..) => {
                let flow = self.chars.get(start) == Some(&'[') && end > start;
                let mut items = Vec::new();
                let close = loop {
                    let (ev, span) = self.next();
                    if let Event::SequenceEnd = ev {
                        break span.0;
                    }
                    let node = self.node(ev, span);
                    let dash = (!flow).then(|| dash_before(self.chars, node.start));
                    items.push(Item { dash, node });
                };
                let end = if flow {
                    close + 1
                } else {
                    items.last().map_or(start, |i| i.node.end)
                };
                // A block sequence starts at its first `-` (the parser may point at the item).
                let start = match items.first() {
                    Some(Item { dash: Some(d), .. }) => *d,
                    _ => start,
                };
                Node {
                    start,
                    end,
                    kind: Kind::Seq { flow, items },
                }
            }
            Event::MappingStart(..) => {
                let flow = self.chars.get(start) == Some(&'{') && end > start;
                let mut entries = Vec::new();
                let close = loop {
                    let (ev, span) = self.next();
                    let Event::Scalar(key, ..) = ev else {
                        // MappingEnd (keys are scalars: `load` rejects any other key).
                        break span.0;
                    };
                    let key_end = span.1;
                    let colon = skip_to(self.chars, key_end, ':');
                    let (vev, vspan) = self.next();
                    let mut value = self.node(vev, vspan);
                    if value.start == value.end && value.start <= colon {
                        // An empty value is reported at the colon; it sits right after it.
                        value.start = colon + 1;
                        value.end = colon + 1;
                    }
                    entries.push(Entry {
                        key: key.into_owned(),
                        key_start: span.0,
                        colon,
                        value,
                    });
                };
                let end = if flow {
                    close + 1
                } else {
                    entries
                        .last()
                        .map_or(start, |e| e.value.end.max(e.colon + 1))
                };
                Node {
                    start,
                    end,
                    kind: Kind::Map { flow, entries },
                }
            }
            _ => unreachable!("the text was accepted by drawnw_syntax::load"),
        }
    }

    fn scalar_end(&self, start: usize, end: usize, style: ScalarStyle) -> usize {
        let c = self.chars;
        match style {
            ScalarStyle::Plain => end,
            ScalarStyle::SingleQuoted => {
                let mut i = start + 1;
                while i < c.len() {
                    if c[i] == '\'' {
                        if c.get(i + 1) == Some(&'\'') {
                            i += 2;
                            continue;
                        }
                        return i + 1;
                    }
                    i += 1;
                }
                end
            }
            ScalarStyle::DoubleQuoted => {
                let mut i = start + 1;
                while i < c.len() {
                    match c[i] {
                        '\\' => i += 2,
                        '"' => return i + 1,
                        _ => i += 1,
                    }
                }
                end
            }
            ScalarStyle::Literal | ScalarStyle::Folded => block_scalar_end(c, start, end),
        }
    }
}

/// The `-` before a block sequence item that starts at `at` (only spaces between).
fn dash_before(c: &[char], at: usize) -> usize {
    let mut i = at;
    while i > 0 && c[i - 1] == ' ' {
        i -= 1;
    }
    debug_assert!(
        i > 0 && c[i - 1] == '-',
        "a block sequence item follows a dash"
    );
    i - 1
}

/// The first `target` at or after `from`.
fn skip_to(c: &[char], from: usize, target: char) -> usize {
    (from..c.len()).find(|&i| c[i] == target).unwrap_or(from)
}

/// End of a literal (`|`) or folded (`>`) scalar's last content line.
///
/// Content lines are the lines after the header that are blank or indented at least as much
/// as the first non-blank one. Comments less indented than that end the scalar.
fn block_scalar_end(c: &[char], start: usize, parser_end: usize) -> usize {
    let limit = parser_end.min(c.len());
    let header_end = line_end(c, start);
    let mut last = header_end;
    let mut indent = None;
    let mut i = header_end;
    while i < limit {
        let line = i + 1;
        if line >= limit {
            break;
        }
        let le = line_end(c, line);
        let text_start = (line..le).find(|&j| c[j] != ' ').unwrap_or(le);
        if text_start < le {
            let col = text_start - line;
            match indent {
                None => indent = Some(col),
                Some(n) if col < n => break,
                _ => {}
            }
            last = le;
        }
        i = le;
    }
    last
}

/// Index of the line break ending the line that contains `at` (or the text's end).
pub(crate) fn line_end(c: &[char], at: usize) -> usize {
    (at..c.len()).find(|&i| c[i] == '\n').unwrap_or(c.len())
}

/// Index of the first character of the line that contains `at`.
pub(crate) fn line_start(c: &[char], at: usize) -> usize {
    (0..at).rev().find(|&i| c[i] == '\n').map_or(0, |i| i + 1)
}

/// Column (0-based) of `at` in its line.
pub(crate) fn column(c: &[char], at: usize) -> usize {
    at - line_start(c, at)
}

/// Whether only spaces come before `at` on its line.
pub(crate) fn first_on_line(c: &[char], at: usize) -> bool {
    c[line_start(c, at)..at].iter().all(|&ch| ch == ' ')
}

/// Whether only spaces and a comment come after `at` on its line.
pub(crate) fn clean_tail(c: &[char], at: usize) -> bool {
    let le = line_end(c, at);
    match (at..le).find(|&i| c[i] != ' ') {
        None => true,
        Some(i) => c[i] == '#',
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(c: &[char], n: &Node) -> String {
        c[n.start..n.end].iter().collect()
    }

    #[test]
    fn nodes_end_where_their_text_ends() {
        let src = "a: \"x\"  # c\nb:\n  - id: 1  # one\n    v: 'q''r'\n  # between\n  - [ x, y ]\nc: { k: v }\nd:\n";
        let c: Vec<char> = src.chars().collect();
        let root = build(&c).unwrap();
        let Kind::Map {
            entries,
            flow: false,
        } = &root.kind
        else {
            panic!()
        };
        assert_eq!(text(&c, &entries[0].value), "\"x\"");
        let Kind::Seq { items, flow: false } = &entries[1].value.kind else {
            panic!()
        };
        assert_eq!(
            text(&c, &entries[1].value),
            "- id: 1  # one\n    v: 'q''r'\n  # between\n  - [ x, y ]"
        );
        assert_eq!(text(&c, &items[0].node), "id: 1  # one\n    v: 'q''r'");
        assert_eq!(c[items[1].dash.unwrap()], '-');
        assert_eq!(text(&c, &items[1].node), "[ x, y ]");
        assert_eq!(text(&c, &entries[2].value), "{ k: v }");
        // An empty value sits right after its colon.
        assert_eq!(entries[3].value.start, entries[3].colon + 1);
        assert_eq!(entries[3].value.end, entries[3].value.start);
    }

    #[test]
    fn indentless_sequences_start_at_their_dash() {
        let c: Vec<char> = "a:\n- 1\n- 2\n".chars().collect();
        let root = build(&c).unwrap();
        let Kind::Map { entries, .. } = &root.kind else {
            panic!()
        };
        assert_eq!(text(&c, &entries[0].value), "- 1\n- 2");
    }

    #[test]
    fn block_scalars_end_at_their_last_line() {
        let c: Vec<char> = "a: |\n  one\n  two\n\n# c\nb: 1\n".chars().collect();
        let root = build(&c).unwrap();
        let Kind::Map { entries, .. } = &root.kind else {
            panic!()
        };
        assert_eq!(text(&c, &entries[0].value), "|\n  one\n  two");
    }
}
