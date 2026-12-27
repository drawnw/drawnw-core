//! Edits made to the text: only the characters of the edited value (and the line breaks
//! around an added or removed entry) change.
//!
//! Each function returns `None` when the text is laid out in a way it does not handle; the
//! caller then rewrites an enclosing value instead. Results are checked by the caller.

use serde_json::Value;

use crate::json;
use crate::render::{self, Ctx, Layout, Written};
use crate::tree::{clean_tail, column, first_on_line, line_end, line_start, Item, Kind, Node};
use crate::Edit;

/// How a node is reached from its parent.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Slot {
    /// The whole document.
    Root,
    /// The value of a block mapping entry.
    Entry { colon: usize, key_start: usize },
    /// An item of a block sequence.
    Item { dash: usize },
    /// Anything inside a flow collection.
    Flow,
}

pub(crate) struct Found<'t> {
    pub node: &'t Node,
    pub slot: Slot,
    pub layout: Layout,
    /// The node is the root's `drawnw` (the version, always quoted).
    pub version: bool,
}

/// The node at `tokens`, if it is written in the text.
pub(crate) fn find<'t>(
    root: &'t Node,
    root_layout: Layout,
    tokens: &[String],
) -> Option<Found<'t>> {
    let mut found = Found {
        node: root,
        slot: Slot::Root,
        layout: root_layout,
        version: false,
    };
    for (depth, t) in tokens.iter().enumerate() {
        let parent_flow = found.node.is_flow();
        found = match &found.node.kind {
            Kind::Map { entries, .. } => {
                let e = entries.iter().find(|e| &e.key == t)?;
                Found {
                    node: &e.value,
                    slot: if parent_flow {
                        Slot::Flow
                    } else {
                        Slot::Entry {
                            colon: e.colon,
                            key_start: e.key_start,
                        }
                    },
                    layout: found.layout.key(t),
                    version: depth == 0
                        && t == "drawnw"
                        && matches!(root_layout, Layout::Map(s) if std::ptr::eq(s, &render::DRAWNW)),
                }
            }
            Kind::Seq { items, .. } => {
                let i = json::index(t, items.len(), false).ok()?;
                let Item { dash, node } = &items[i];
                Found {
                    node,
                    slot: match dash {
                        Some(d) if !parent_flow => Slot::Item { dash: *d },
                        _ => Slot::Flow,
                    },
                    layout: found.layout.item(),
                    version: false,
                }
            }
            Kind::Scalar => return None,
        };
    }
    Some(found)
}

fn splice(c: &[char], from: usize, to: usize, with: &str) -> Vec<char> {
    let mut out = Vec::with_capacity(c.len() + with.len());
    out.extend_from_slice(&c[..from]);
    out.extend(with.chars());
    out.extend_from_slice(&c[to..]);
    out
}

/// The text with the edit made, or `None` to let the caller rewrite an enclosing value.
pub(crate) fn apply(
    c: &[char],
    root: &Node,
    root_layout: Layout,
    edit: &Edit,
    tokens: &[String],
    expected: &Value,
) -> Option<Vec<char>> {
    let (last, parents) = tokens.split_last()?;
    let parent = find(root, root_layout, parents)?;
    match edit {
        Edit::Set { value, .. } => match find(root, root_layout, tokens) {
            Some(found) => replace(c, &found, value),
            None => add_entry(c, &parent, last, value, expected, parents),
        },
        Edit::Insert { value, .. } => insert_item(c, &parent, last, value, expected, parents),
        Edit::Remove { .. } => remove(c, &parent, last, expected, parents),
    }
}

/// Writes `v` in place of the node `found`.
pub(crate) fn replace(c: &[char], found: &Found, v: &Value) -> Option<Vec<char>> {
    let node = found.node;
    match found.slot {
        Slot::Root => {
            let text = match v {
                Value::Object(m) if !m.is_empty() => {
                    render::map_lines(m, found.layout.shape(), 0).join("\n")
                }
                _ => match render::value(v, found.layout, 0) {
                    Written::Inline(s) => s,
                    Written::Lines(lines) => {
                        lines.iter().map(|l| &l[2..]).collect::<Vec<_>>().join("\n")
                    }
                },
            };
            Some(format!("{text}\n").chars().collect())
        }
        Slot::Flow => {
            let shape = found.layout.shape();
            Some(splice(c, node.start, node.end, &render::flow(v, shape)))
        }
        Slot::Entry { colon, key_start } => {
            let col = column(c, key_start);
            let written = if found.version && v.is_string() {
                Written::Inline(render::quoted(v.as_str().unwrap_or_default()))
            } else {
                render::value(v, found.layout, col)
            };
            match written {
                // A scalar in place of a scalar keeps the spacing around it.
                Written::Inline(s)
                    if matches!(node.kind, Kind::Scalar) && node.end > node.start =>
                {
                    Some(splice(c, node.start, node.end, &s))
                }
                Written::Inline(s) => Some(splice(c, colon + 1, node.end, &format!(" {s}"))),
                Written::Lines(lines) => Some(splice(
                    c,
                    colon + 1,
                    node.end,
                    &format!("\n{}", lines.join("\n")),
                )),
            }
        }
        Slot::Item { dash } => {
            let col = column(c, dash);
            let flow_items = matches!(found.layout, Layout::FlowMap(_));
            let lines = render::item_lines(v, found.layout.shape(), flow_items, col);
            if matches!(node.kind, Kind::Scalar)
                && node.end > node.start
                && lines.len() == 1
                && !v.is_object()
                && !v.is_array()
            {
                return Some(splice(
                    c,
                    node.start,
                    node.end,
                    &render::scalar(v, Ctx::Block),
                ));
            }
            Some(splice(c, dash, node.end, &lines.join("\n")[col..]))
        }
    }
}

/// Adds `key: v` to the mapping `parent` (the key is not there yet).
fn add_entry(
    c: &[char],
    parent: &Found,
    key: &str,
    v: &Value,
    expected: &Value,
    parents: &[String],
) -> Option<Vec<char>> {
    let Kind::Map { flow, entries } = &parent.node.kind else {
        return None;
    };
    let shape = parent.layout.shape();
    let rank = render::rank(shape, key);
    let next = entries
        .iter()
        .position(|e| render::rank(shape, &e.key) > rank);
    if entries.is_empty() {
        // `{}`: write the whole mapping anew.
        return replace(c, parent, at(expected, parents)?);
    }
    let one: serde_json::Map<String, Value> = [(key.to_string(), v.clone())].into_iter().collect();
    if *flow {
        let text = render::flow(&Value::Object(one), shape);
        let inner = &text[2..text.len() - 2]; // without `{ ` and ` }`
        return Some(match next {
            Some(j) => splice(
                c,
                entries[j].key_start,
                entries[j].key_start,
                &format!("{inner}, "),
            ),
            None => {
                let end = entries.last()?.value.end;
                splice(c, end, end, &format!(", {inner}"))
            }
        });
    }
    let col = column(c, entries[0].key_start);
    let lines = render::map_lines(&one, shape, col).join("\n");
    // A blank line before each top-level array, as in the reference's examples.
    let blank = matches!(parent.slot, Slot::Root) && v.as_array().is_some_and(|a| !a.is_empty());
    match next {
        Some(j) => {
            let ks = entries[j].key_start;
            if !first_on_line(c, ks) {
                return None;
            }
            let at = line_start(c, ks);
            Some(splice(
                c,
                at,
                at,
                &format!("{lines}\n{}", if blank { "\n" } else { "" }),
            ))
        }
        None => {
            let last = entries.last()?;
            let end = last.value.end.max(last.colon + 1);
            let at = line_end(c, end);
            Some(splice(
                c,
                at,
                at,
                &format!("\n{}{lines}", if blank { "\n" } else { "" }),
            ))
        }
    }
}

/// Inserts `v` into the sequence `parent` before item `token` (`-`: at the end).
fn insert_item(
    c: &[char],
    parent: &Found,
    token: &str,
    v: &Value,
    expected: &Value,
    parents: &[String],
) -> Option<Vec<char>> {
    let Kind::Seq { flow, items } = &parent.node.kind else {
        return None;
    };
    let i = json::index(token, items.len(), true).ok()?;
    if items.is_empty() {
        // `[]`: write the whole sequence anew (as a block if its layout says so).
        return replace(c, parent, at(expected, parents)?);
    }
    let item_layout = parent.layout.item();
    if *flow {
        let text = render::flow(v, item_layout.shape());
        return Some(if i < items.len() {
            let s = items[i].node.start;
            splice(c, s, s, &format!("{text}, "))
        } else {
            let e = items.last()?.node.end;
            splice(c, e, e, &format!(", {text}"))
        });
    }
    let first_dash = items[0].dash?;
    let col = column(c, first_dash);
    let flow_items = matches!(
        parent.layout,
        Layout::Seq {
            flow_items: true,
            ..
        }
    );
    let lines = render::item_lines(v, item_layout.shape(), flow_items, col).join("\n");
    if i < items.len() {
        let d = items[i].dash?;
        if !first_on_line(c, d) {
            return None;
        }
        let at = line_start(c, d);
        Some(splice(c, at, at, &format!("{lines}\n")))
    } else {
        let at = line_end(c, items.last()?.node.end);
        Some(splice(c, at, at, &format!("\n{lines}")))
    }
}

/// Removes the entry or item `token` of `parent`.
fn remove(
    c: &[char],
    parent: &Found,
    token: &str,
    expected: &Value,
    parents: &[String],
) -> Option<Vec<char>> {
    // (start, end) of each member's own text, and where its line-based removal would begin.
    let (flow, spans): (bool, Vec<(usize, usize, usize)>) = match &parent.node.kind {
        Kind::Map { flow, entries } => (
            *flow,
            entries
                .iter()
                .map(|e| (e.key_start, e.value.end.max(e.colon + 1), e.key_start))
                .collect(),
        ),
        Kind::Seq { flow, items } => (
            *flow,
            items
                .iter()
                .map(|it| {
                    (
                        it.dash.unwrap_or(it.node.start),
                        it.node.end,
                        it.dash.unwrap_or(it.node.start),
                    )
                })
                .collect(),
        ),
        Kind::Scalar => return None,
    };
    let j = match &parent.node.kind {
        Kind::Map { entries, .. } => entries.iter().position(|e| e.key == token)?,
        _ => json::index(token, spans.len(), false).ok()?,
    };
    let n = spans.len();
    if n == 1 {
        // The last member: an empty `{}` / `[]` in its place.
        return replace(c, parent, at(expected, parents)?);
    }
    let (start, end, line_from) = spans[j];
    if flow {
        return Some(if j + 1 < n {
            splice(c, start, spans[j + 1].0, "")
        } else {
            splice(c, spans[j - 1].1, end, "")
        });
    }
    if !first_on_line(c, line_from) {
        // `- first: x` (the first entry shares its line with the dash): pull the next one up.
        let is_map = matches!(parent.node.kind, Kind::Map { .. });
        if is_map && j == 0 {
            return Some(splice(c, start, spans[1].0, ""));
        }
        return None;
    }
    if !clean_tail(c, end) {
        return None;
    }
    let from = line_start(c, line_from);
    let to = (line_end(c, end) + 1).min(c.len());
    Some(splice(c, from, to, ""))
}

/// The value at `tokens` in `doc`.
fn at<'v>(doc: &'v Value, tokens: &[String]) -> Option<&'v Value> {
    tokens.iter().try_fold(doc, |v, t| match v {
        Value::Array(a) => a.get(json::index(t, a.len(), false).ok()?),
        Value::Object(m) => m.get(t),
        _ => None,
    })
}

/// Rewrites the value at `tokens` (an ancestor of an edit that could not be made in place).
pub(crate) fn rewrite(
    c: &[char],
    root: &Node,
    root_layout: Layout,
    tokens: &[String],
    expected: &Value,
) -> Option<Vec<char>> {
    let found = find(root, root_layout, tokens)?;
    replace(c, &found, at(expected, tokens)?)
}
