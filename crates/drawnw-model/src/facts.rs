//! Reading the facts of a drawnw file loosely: from any JSON value, including a draft that does
//! not match the schema. What cannot be read is skipped, never an error.

use std::collections::HashMap;

use serde::Serialize;
use serde_json::Value;

use crate::address;

/// The elements of a top-level collection (`areas`, `devices`, …), or none.
pub fn items<'a>(facts: &'a Value, key: &str) -> &'a [Value] {
    facts
        .get(key)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

/// The string at `key` of an object, or `None`.
pub fn str_at<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}

/// ID → index of the first element of the collection `key` with that ID (as U-1 keeps the first).
pub fn ids<'a>(facts: &'a Value, key: &str) -> HashMap<&'a str, usize> {
    let mut map = HashMap::new();
    for (i, v) in items(facts, key).iter().enumerate() {
        if let Some(id) = str_at(v, "id") {
            map.entry(id).or_insert(i);
        }
    }
    map
}

/// An interface in a segment it names, with its addresses in that segment's network.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Tap {
    /// JSON Pointer to the interface (`/devices/0/interfaces/1`).
    pub interface: String,
    /// The segment's ID.
    pub segment: String,
    /// The host parts (H-1〜H-3) of the addresses in the segment's network: `ipv4`, then `ipv6`.
    /// Never empty: a pair with no address in the network is left out (no line, B-4).
    pub addresses: Vec<String>,
}

/// Every interface and segment it names (in `segments`, with the first segment of that ID)
/// whose network holds one of its addresses: the lines of kind bus (B-4).
pub fn taps(facts: &Value) -> Vec<Tap> {
    let segments = items(facts, "segments");
    let segment_ids = ids(facts, "segments");
    let mut out = Vec::new();
    for (di, device) in items(facts, "devices").iter().enumerate() {
        for (ii, iface) in items(device, "interfaces").iter().enumerate() {
            let mut seen = Vec::new();
            for sid in items(iface, "segments").iter().filter_map(Value::as_str) {
                if seen.contains(&sid) {
                    continue;
                }
                seen.push(sid);
                let Some(&si) = segment_ids.get(sid) else {
                    continue;
                };
                let addresses: Vec<String> = [("ipv4", false), ("ipv6", true)]
                    .into_iter()
                    .filter_map(|(field, v6)| {
                        address::host(str_at(iface, field)?, str_at(&segments[si], field)?, v6)
                    })
                    .collect();
                if !addresses.is_empty() {
                    out.push(Tap {
                        interface: format!("/devices/{di}/interfaces/{ii}"),
                        segment: sid.to_string(),
                        addresses,
                    });
                }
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
    fn taps_of_a_draft() {
        let facts = json!({
            "segments": [
                { "id": "a", "ipv4": "10.0.1.0/24", "ipv6": "2001:db8:1::/64" },
                { "id": "b", "ipv4": "10.0.2.0/24" },
                { "id": "a", "ipv4": "10.9.9.0/24" },
                "not an object"
            ],
            "devices": [
                { "id": "d1", "interfaces": [
                    { "id": "p1", "ipv4": "10.0.1.5/24", "ipv6": "2001:db8:1::5", "segments": ["a", "a", "b", "x", 3] },
                    { "id": "p2", "ipv4": "10.0.2.01", "segments": ["b"] },
                    { "id": "p3", "segments": ["a"] }
                ]},
                { "interfaces": "none" },
                7
            ]
        });
        assert_eq!(
            taps(&facts),
            vec![Tap {
                interface: "/devices/0/interfaces/0".into(),
                segment: "a".into(),
                addresses: vec![".5".into(), "::5".into()],
            }]
        );
        assert_eq!(taps(&json!(null)), vec![]);
        assert_eq!(ids(&facts, "segments").get("a"), Some(&0));
    }
}
