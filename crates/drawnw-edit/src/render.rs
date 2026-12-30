//! Writing new values as YAML text, in the conventional layout of each format.
//!
//! Only new text is written here; text already in the document is never rewritten.
//! How a format is written is given by a [`Shape`]: this crate has the drawnw file's ([`DRAWNW`],
//! key order and inline arrays of the drawnw reference); other formats bring their own.
//! Scalars are left unquoted only when reading them back gives the same value.

use serde_json::Value;

/// How the members of an object are laid out.
pub struct Shape {
    /// Conventional key order. Keys not listed come after, in their own order.
    pub order: &'static [&'static str],
    /// Keys whose string value is always written in double quotes (a version: `drawnw: "0.3.0"`).
    pub quoted: &'static [&'static str],
    pub children: &'static [(&'static str, Child)],
}

/// How the value under a key is laid out.
pub enum Child {
    Map(&'static Shape),
    /// An object written inline: `include: { areas: [ hq ] }`.
    FlowMap(&'static Shape),
    Seq {
        items: &'static Shape,
        /// `[ a, b ]` instead of one `- ` line per item.
        flow: bool,
        /// Object items written `- { a: b }`.
        flow_items: bool,
    },
}

/// No known layout: keys in their own order, arrays as blocks.
pub static NONE: Shape = Shape {
    order: &[],
    quoted: &[],
    children: &[],
};
static ENDPOINT: Shape = Shape {
    order: &["device", "interface", "cloud", "unknown", "none"],
    quoted: &[],
    children: &[],
};
static INTERFACE: Shape = Shape {
    order: &[
        "id",
        "name",
        "ipv4",
        "ipv6",
        "lag",
        "mgmt",
        "segments",
        "description",
    ],
    quoted: &[],
    children: &[(
        "segments",
        Child::Seq {
            items: &NONE,
            flow: true,
            flow_items: false,
        },
    )],
};
static NETWORK: Shape = Shape {
    order: &["id", "name", "description"],
    quoted: &[],
    children: &[],
};
static AREA: Shape = Shape {
    order: &["id", "name", "parent", "location", "description"],
    quoted: &[],
    children: &[],
};
static DEVICE: Shape = Shape {
    order: &[
        "id",
        "name",
        "area",
        "role",
        "platform",
        "redundancy_group",
        "interfaces",
        "description",
    ],
    quoted: &[],
    children: &[(
        "interfaces",
        Child::Seq {
            items: &INTERFACE,
            flow: false,
            flow_items: false,
        },
    )],
};
static CLOUD: Shape = Shape {
    order: &["id", "name", "kind", "description"],
    quoted: &[],
    children: &[],
};
static CIRCUIT: Shape = Shape {
    order: &[
        "id",
        "provider",
        "service",
        "circuit_id",
        "bandwidth",
        "status",
        "description",
    ],
    quoted: &[],
    children: &[],
};
static LINK: Shape = Shape {
    order: &[
        "type",
        "endpoints",
        "circuit",
        "label",
        "speed",
        "media",
        "description",
    ],
    quoted: &[],
    children: &[(
        "endpoints",
        Child::Seq {
            items: &ENDPOINT,
            flow: false,
            flow_items: true,
        },
    )],
};
static SEGMENT: Shape = Shape {
    order: &["id", "areas", "name", "vlan", "ipv4", "ipv6", "description"],
    quoted: &[],
    children: &[(
        "areas",
        Child::Seq {
            items: &NONE,
            flow: true,
            flow_items: false,
        },
    )],
};
/// A drawnw file (reference.md).
pub static DRAWNW: Shape = Shape {
    order: &[
        "drawnw", "network", "areas", "devices", "clouds", "circuits", "links", "segments",
    ],
    quoted: &["drawnw"],
    children: &[
        ("network", Child::Map(&NETWORK)),
        (
            "areas",
            Child::Seq {
                items: &AREA,
                flow: false,
                flow_items: false,
            },
        ),
        (
            "devices",
            Child::Seq {
                items: &DEVICE,
                flow: false,
                flow_items: false,
            },
        ),
        (
            "clouds",
            Child::Seq {
                items: &CLOUD,
                flow: false,
                flow_items: false,
            },
        ),
        (
            "circuits",
            Child::Seq {
                items: &CIRCUIT,
                flow: false,
                flow_items: false,
            },
        ),
        (
            "links",
            Child::Seq {
                items: &LINK,
                flow: false,
                flow_items: false,
            },
        ),
        (
            "segments",
            Child::Seq {
                items: &SEGMENT,
                flow: false,
                flow_items: false,
            },
        ),
    ],
};

/// How a node is laid out: an object with a shape, an array (with its items' shape), or unknown.
#[derive(Clone, Copy)]
pub(crate) enum Layout {
    Map(&'static Shape),
    /// An object written inline (`- { device: r1, interface: ge0 }`).
    FlowMap(&'static Shape),
    Seq {
        items: &'static Shape,
        flow: bool,
        flow_items: bool,
    },
    Any,
}

impl Layout {
    pub fn of(child: Option<&'static Child>) -> Layout {
        match child {
            Some(Child::Map(s)) => Layout::Map(s),
            Some(Child::FlowMap(s)) => Layout::FlowMap(s),
            Some(Child::Seq {
                items,
                flow,
                flow_items,
            }) => Layout::Seq {
                items,
                flow: *flow,
                flow_items: *flow_items,
            },
            None => Layout::Any,
        }
    }

    /// The layout of the value under `key` of this object.
    pub fn key(self, key: &str) -> Layout {
        match self {
            Layout::Map(s) | Layout::FlowMap(s) => Layout::of(child(s, key)),
            _ => Layout::Any,
        }
    }

    /// The layout of an item of this array.
    pub fn item(self) -> Layout {
        match self {
            Layout::Seq {
                items,
                flow_items: true,
                ..
            } => Layout::FlowMap(items),
            Layout::Seq { items, .. } => Layout::Map(items),
            _ => Layout::Any,
        }
    }

    /// The shape of this object (or of this array's items).
    pub fn shape(self) -> &'static Shape {
        match self {
            Layout::Map(s) | Layout::FlowMap(s) | Layout::Seq { items: s, .. } => s,
            Layout::Any => &NONE,
        }
    }
}

/// Where a value is written.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Ctx {
    Block,
    Flow,
}

/// The shape of the value under `key` of an object with shape `shape`.
pub(crate) fn child(shape: &'static Shape, key: &str) -> Option<&'static Child> {
    shape
        .children
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, c)| c)
}

/// Rank of `key` in `shape`'s order (unlisted keys rank last).
pub(crate) fn rank(shape: &Shape, key: &str) -> usize {
    shape
        .order
        .iter()
        .position(|k| *k == key)
        .unwrap_or(shape.order.len())
}

/// The members of `map` in the shape's order.
fn ordered<'v>(
    map: &'v serde_json::Map<String, Value>,
    shape: &Shape,
) -> Vec<(&'v String, &'v Value)> {
    let mut items: Vec<_> = map.iter().collect();
    items.sort_by_key(|(k, _)| rank(shape, k));
    items
}

/// A scalar (or an empty collection) as it is written in `ctx`.
pub(crate) fn scalar(v: &Value, ctx: Ctx) -> String {
    match v {
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => string(s, ctx),
        Value::Array(a) if a.is_empty() => "[]".into(),
        Value::Object(m) if m.is_empty() => "{}".into(),
        _ => flow(v, &NONE),
    }
}

/// A string, unquoted when reading it back in `ctx` gives the same string.
pub(crate) fn string(s: &str, ctx: Ctx) -> String {
    if plain_reads_back(s, ctx) {
        s.to_string()
    } else {
        quoted(s)
    }
}

/// A double-quoted string.
pub(crate) fn quoted(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c if (c as u32) < 0x20 || c == '\u{7f}' => {
                out.push_str(&format!("\\u{:04x}", c as u32))
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Whether `s` may be written plain by the YAML 1.2 grammar (ns-plain-first, ns-plain-safe):
/// it starts with no indicator (`?`, `:` and `-` only before a safe character), and inside a flow
/// collection holds no flow indicator. Reading back alone does not tell: some parsers accept
/// more than the grammar does (`{ area: ? }`), and others do not.
fn plain_allowed(s: &str, ctx: Ctx) -> bool {
    const FLOW: [char; 5] = [',', '[', ']', '{', '}'];
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    let safe = |c: char| !(c.is_whitespace() || ctx == Ctx::Flow && FLOW.contains(&c));
    let first_ok = match first {
        '?' | ':' | '-' => chars.next().is_some_and(safe),
        ',' | '[' | ']' | '{' | '}' | '#' | '&' | '*' | '!' | '|' | '>' | '\'' | '"' | '%'
        | '@' | '`' => false,
        _ => true,
    };
    first_ok && !(ctx == Ctx::Flow && s.contains(FLOW))
}

fn plain_reads_back(s: &str, ctx: Ctx) -> bool {
    if s.is_empty() || s.contains(['\n', '\r', '\t']) || s.trim() != s || !plain_allowed(s, ctx) {
        return false;
    }
    let probe = match ctx {
        Ctx::Block => format!("k: {s}\n"),
        Ctx::Flow => format!("k: [{s}]\n"),
    };
    let Ok(loaded) = drawnw_syntax::load(&probe) else {
        return false;
    };
    let got = match ctx {
        Ctx::Block => loaded.value.get("k"),
        Ctx::Flow => loaded.value.get("k").and_then(|a| a.get(0)),
    };
    let one_item = ctx == Ctx::Block || loaded.value["k"].as_array().is_some_and(|a| a.len() == 1);
    one_item && got == Some(&Value::String(s.to_string()))
}

/// A value written inline: `[ a, b ]`, `{ k: v }` or a scalar.
pub(crate) fn flow(v: &Value, shape: &'static Shape) -> String {
    match v {
        Value::Array(a) if !a.is_empty() => {
            let items: Vec<String> = a.iter().map(|x| flow(x, shape)).collect();
            format!("[ {} ]", items.join(", "))
        }
        Value::Object(m) if !m.is_empty() => {
            let items: Vec<String> = ordered(m, shape)
                .into_iter()
                .map(|(k, x)| {
                    let inner = Layout::of(child(shape, k)).shape();
                    format!("{}: {}", string(k, Ctx::Flow), flow(x, inner))
                })
                .collect();
            format!("{{ {} }}", items.join(", "))
        }
        _ => scalar(v, Ctx::Flow),
    }
}

/// How the value under a key with layout `child` is written after `key:` or `- `.
pub(crate) enum Written {
    /// On the same line: `key: value`.
    Inline(String),
    /// On the following lines, already indented.
    Lines(Vec<String>),
}

/// Writes `v`, laid out as `layout` says, after a key at column `col` (`key: v`).
pub(crate) fn value(v: &Value, layout: Layout, col: usize) -> Written {
    match (v, layout) {
        (
            Value::Array(a),
            Layout::Seq {
                items, flow: true, ..
            },
        ) if !a.is_empty() => Written::Inline(flow(v, items)),
        (
            Value::Array(a),
            Layout::Seq {
                items, flow_items, ..
            },
        ) if !a.is_empty() => Written::Lines(seq_lines(a, items, flow_items, col + 2)),
        (Value::Array(a), _) if !a.is_empty() => {
            Written::Lines(seq_lines(a, &NONE, false, col + 2))
        }
        (Value::Object(m), Layout::FlowMap(s)) if !m.is_empty() => Written::Inline(flow(v, s)),
        (Value::Object(m), _) if !m.is_empty() => {
            Written::Lines(map_lines(m, layout.shape(), col + 2))
        }
        _ => Written::Inline(scalar(v, Ctx::Block)),
    }
}

/// The lines of a block mapping whose keys are at column `col`.
pub(crate) fn map_lines(
    m: &serde_json::Map<String, Value>,
    shape: &'static Shape,
    col: usize,
) -> Vec<String> {
    let pad = " ".repeat(col);
    let mut out = Vec::new();
    for (k, v) in ordered(m, shape) {
        let key = string(k, Ctx::Block);
        let quote = shape.quoted.contains(&k.as_str()) && v.is_string();
        match value(v, Layout::of(child(shape, k)), col) {
            Written::Inline(_) if quote => out.push(format!(
                "{pad}{key}: {}",
                quoted(v.as_str().unwrap_or_default())
            )),
            Written::Inline(s) => out.push(format!("{pad}{key}: {s}")),
            Written::Lines(lines) => {
                out.push(format!("{pad}{key}:"));
                out.extend(lines);
            }
        }
    }
    out
}

/// The lines of a block sequence whose dashes are at column `col`.
pub(crate) fn seq_lines(
    a: &[Value],
    items: &'static Shape,
    flow_items: bool,
    col: usize,
) -> Vec<String> {
    a.iter()
        .flat_map(|v| item_lines(v, items, flow_items, col))
        .collect()
}

/// The lines of one block sequence item whose dash is at column `col`.
pub(crate) fn item_lines(
    v: &Value,
    items: &'static Shape,
    flow_items: bool,
    col: usize,
) -> Vec<String> {
    let pad = " ".repeat(col);
    match v {
        Value::Object(m) if !m.is_empty() && !flow_items => {
            // `- first: x` then the other keys under `first`.
            let mut lines = map_lines(m, items, col + 2);
            lines[0] = format!("{pad}- {}", lines[0].trim_start());
            lines
        }
        Value::Object(_) | Value::Array(_) => vec![format!("{pad}- {}", flow(v, items))],
        _ => vec![format!("{pad}- {}", scalar(v, Ctx::Block))],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn strings_are_quoted_only_when_needed() {
        assert_eq!(string("hq-sw01", Ctx::Block), "hq-sw01");
        assert_eq!(string("本社", Ctx::Block), "本社");
        assert_eq!(string("ge-0/0/0", Ctx::Block), "ge-0/0/0");
        assert_eq!(string("10.0.0.1/24", Ctx::Block), "10.0.0.1/24");
        for s in [
            "true", "10", "0.1", "null", "~", "", " x", "a: b", "a #b", "- x", "[x]", "x\ny", "'q'",
        ] {
            assert!(string(s, Ctx::Block).starts_with('"'), "{s}");
        }
        assert_eq!(string("yes", Ctx::Block), "yes"); // a string in YAML 1.2
        assert_eq!(string("a,b", Ctx::Block), "a,b");
        assert_eq!(string("a,b", Ctx::Flow), "\"a,b\"");
        assert_eq!(quoted("a\"b\\c\n"), "\"a\\\"b\\\\c\\n\"");
    }

    #[test]
    fn devices_are_written_in_the_reference_layout() {
        let v = json!({
            "role": "router", "id": "r1", "area": "hq",
            "interfaces": [{"segments": ["a", "b"], "id": "ge0"}]
        });
        let lines = item_lines(&v, &DEVICE, false, 2);
        assert_eq!(
            lines.join("\n"),
            "  - id: r1\n    area: hq\n    role: router\n    interfaces:\n      - id: ge0\n        segments: [ a, b ]"
        );
    }

    #[test]
    fn endpoints_are_written_inline() {
        let v = json!({"type": "cable", "endpoints": [{"interface": "ge0", "device": "r1"}, {"unknown": true}]});
        assert_eq!(
            item_lines(&v, &LINK, false, 2).join("\n"),
            "  - type: cable\n    endpoints:\n      - { device: r1, interface: ge0 }\n      - { unknown: true }"
        );
    }

    #[test]
    fn indicators_are_quoted_where_the_grammar_wants_it() {
        for (text, ctx, want) in [
            ("?", Ctx::Flow, "\"?\""),
            ("?", Ctx::Block, "\"?\""),
            ("-", Ctx::Block, "\"-\""),
            (":", Ctx::Flow, "\":\""),
            ("? x", Ctx::Block, "\"? x\""),
            ("?x", Ctx::Block, "?x"),
            ("-x", Ctx::Flow, "-x"),
            ("-[", Ctx::Flow, "\"-[\""),
            ("a,b", Ctx::Flow, "\"a,b\""),
            ("a,b", Ctx::Block, "a,b"),
            ("x]", Ctx::Flow, "\"x]\""),
            ("@home", Ctx::Block, "\"@home\""),
            ("%x", Ctx::Block, "\"%x\""),
            ("ge0/1", Ctx::Flow, "ge0/1"),
            ("本社", Ctx::Flow, "本社"),
        ] {
            assert_eq!(string(text, ctx), want, "{text} {ctx:?}");
        }
    }

    #[test]
    fn the_version_is_quoted() {
        let m = json!({"network": {"id": "n"}, "drawnw": "0.3.0"});
        assert_eq!(
            map_lines(m.as_object().unwrap(), &DRAWNW, 0).join("\n"),
            "drawnw: \"0.3.0\"\nnetwork:\n  id: n"
        );
    }
}
