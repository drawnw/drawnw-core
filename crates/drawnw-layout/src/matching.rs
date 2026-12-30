//! Cells that do not match the facts. The spec ignores such cells (layout/spec.md P-1, P-2), so
//! they are not errors, but they are likely mistakes: warnings defined here, not by the spec.
//!
//! - `LW-1`: a second cell (or later) of the same element (P-1: only the first is used)
//! - `LW-2`: a cell of an element the facts do not have (P-2: it is ignored), such as one left
//!   behind when an ID was changed in the drawnw file
//!
//! IDs in `show` that the facts do not have are allowed by the spec (S-6) and not reported.
//! Both files are read loosely: what cannot be read (a schema violation) is skipped.

use std::collections::HashMap;

use drawnw_model::facts::{ids, items, str_at};
use serde_json::Value;

/// `LW-1`: a second cell of the same element.
pub const LW1: &str = "LW-1";
/// `LW-2`: a cell of an element the facts do not have.
pub const LW2: &str = "LW-2";

/// The element a cell names, as written in it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Element {
    /// `area`, `device`, `cloud` or `segment`, and its ID.
    Named { kind: &'static str, id: String },
    /// `unknown` or `none`: the placeholder end of a link, named by the link's other end.
    End {
        kind: &'static str,
        device: String,
        interface: String,
    },
}

impl std::fmt::Display for Element {
    /// As in the file: `device: rt01`, `unknown: { device: rt01, interface: ge0 }`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Element::Named { kind, id } => write!(f, "{kind}: {id}"),
            Element::End {
                kind,
                device,
                interface,
            } => write!(f, "{kind}: {{ device: {device}, interface: {interface} }}"),
        }
    }
}

const NAMED: [(&str, &str); 4] = [
    ("area", "areas"),
    ("device", "devices"),
    ("cloud", "clouds"),
    ("segment", "segments"),
];
const ENDS: [&str; 2] = ["unknown", "none"];

/// The element a cell names, or `None` if it names none that can be read.
pub fn element(cell: &Value) -> Option<Element> {
    for (kind, _) in NAMED {
        if let Some(id) = str_at(cell, kind) {
            return Some(Element::Named {
                kind,
                id: id.to_string(),
            });
        }
    }
    for kind in ENDS {
        let Some(other) = cell.get(kind) else {
            continue;
        };
        if let (Some(device), Some(interface)) =
            (str_at(other, "device"), str_at(other, "interface"))
        {
            return Some(Element::End {
                kind,
                device: device.to_string(),
                interface: interface.to_string(),
            });
        }
    }
    None
}

/// One cell that does not match the facts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Finding {
    /// `LW-1`: the cell at `index` names the same element as the cell at `first`.
    Duplicate {
        index: usize,
        element: Element,
        first: usize,
    },
    /// `LW-2`: the cell at `index` names an element the facts do not have.
    Unknown { index: usize, element: Element },
}

impl Finding {
    pub fn rule(&self) -> &'static str {
        match self {
            Finding::Duplicate { .. } => LW1,
            Finding::Unknown { .. } => LW2,
        }
    }

    /// JSON Pointer to the cell (`/layout/3`).
    pub fn pointer(&self) -> String {
        match self {
            Finding::Duplicate { index, .. } | Finding::Unknown { index, .. } => {
                format!("/layout/{index}")
            }
        }
    }
}

/// Whether the facts have the element.
fn exists(element: &Element, facts: &Value) -> bool {
    match element {
        Element::Named { kind, id } => {
            let key = NAMED.iter().find(|(k, _)| k == kind).map_or("", |(_, c)| c);
            ids(facts, key).contains_key(id.as_str())
        }
        // A link with that placeholder at one end and the interface at the other.
        Element::End {
            kind,
            device,
            interface,
        } => items(facts, "links").iter().any(|link| {
            let eps = items(link, "endpoints");
            eps.len() == 2
                && (0..2).any(|i| {
                    eps[i].get(*kind) == Some(&Value::Bool(true))
                        && str_at(&eps[1 - i], "device") == Some(device)
                        && str_at(&eps[1 - i], "interface") == Some(interface)
                })
        }),
    }
}

/// The cells of `view` that do not match `facts` (a drawnw file's value, a draft too), in order.
/// A cell that is a second one of an element is not also reported as unknown.
pub fn check(view: &Value, facts: &Value) -> Vec<Finding> {
    let mut first: HashMap<Element, usize> = HashMap::new();
    let mut out = Vec::new();
    for (index, cell) in items(view, "layout").iter().enumerate() {
        let Some(element) = element(cell) else {
            continue;
        };
        if let Some(&first) = first.get(&element) {
            out.push(Finding::Duplicate {
                index,
                element,
                first,
            });
        } else {
            first.insert(element.clone(), index);
            if !exists(&element, facts) {
                out.push(Finding::Unknown { index, element });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reports_second_cells_and_unknown_elements() {
        let facts = json!({
            "areas": [{ "id": "hq" }],
            "devices": [{ "id": "rt01" }, { "id": "sw01" }],
            "segments": [{ "id": "s" }],
            "links": [{ "type": "cable", "endpoints": [{ "device": "rt01", "interface": "ge0" }, { "unknown": true }] }]
        });
        let view = json!({ "layout": [
            { "device": "rt01", "row": 0, "column": 0 },
            { "device": "rt99", "row": 0, "column": 1 },
            { "device": "rt01", "row": 2, "column": 3 },
            { "area": "hq", "row": 0, "column": 0 },
            { "segment": "s", "row": 1, "column": 0 },
            { "unknown": { "device": "rt01", "interface": "ge0" }, "row": 1, "column": 0 },
            { "none": { "device": "rt01", "interface": "ge0" }, "row": 1, "column": 1 },
            { "device": "rt99", "row": 3, "column": 0 },
            { "row": 0, "column": 0 },
            "not a cell"
        ]});
        let found: Vec<(String, &str)> = check(&view, &facts)
            .iter()
            .map(|f| (f.pointer(), f.rule()))
            .collect();
        assert_eq!(
            found,
            [
                ("/layout/1".into(), LW2),
                ("/layout/2".into(), LW1),
                ("/layout/6".into(), LW2),
                ("/layout/7".into(), LW1),
            ]
        );
        assert_eq!(
            element(&view["layout"][5]).unwrap().to_string(),
            "unknown: { device: rt01, interface: ge0 }"
        );
    }

    #[test]
    fn anything_goes_without_readable_facts() {
        let view = json!({ "layout": [{ "device": "d", "row": 0, "column": 0 }] });
        assert_eq!(check(&view, &json!(null)).len(), 1);
        assert_eq!(check(&json!({ "layout": 3 }), &json!({})), vec![]);
    }
}
