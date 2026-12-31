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

/// The IDs of the segments whose network holds the interface address `address` (spec.md §7, M-1):
/// its `ipv4` / `ipv6` (`v6`) against theirs, each ID once, in the order of `segments`.
pub fn candidates(facts: &Value, address: &str, v6: bool) -> Vec<String> {
    let field = if v6 { "ipv6" } else { "ipv4" };
    let mut out: Vec<String> = Vec::new();
    for seg in items(facts, "segments") {
        let (Some(id), Some(network)) = (str_at(seg, "id"), str_at(seg, field)) else {
            continue;
        };
        if address::host(address, network, v6).is_some() && !out.iter().any(|x| x == id) {
            out.push(id.to_string());
        }
    }
    out
}

/// Which segment an interface with an address belongs to (spec.md §7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Membership {
    /// JSON Pointer to the interface (`/devices/0/interfaces/1`).
    pub interface: String,
    /// The segment it belongs to: the one candidate (M-2). None with no candidate or several (M-3).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub segment: Option<String>,
    /// The segments whose network holds one of its addresses (M-1): `ipv4`'s, then `ipv6`'s.
    pub candidates: Vec<String>,
}

/// The membership of every interface with an `ipv4` or `ipv6` written (spec.md §7), in order.
/// Interfaces without an address belong to no segment and are left out.
pub fn memberships(facts: &Value) -> Vec<Membership> {
    let mut out = Vec::new();
    for (di, device) in items(facts, "devices").iter().enumerate() {
        for (ii, iface) in items(device, "interfaces").iter().enumerate() {
            let addresses: Vec<(&str, bool)> = [("ipv4", false), ("ipv6", true)]
                .into_iter()
                .filter_map(|(field, v6)| Some((str_at(iface, field)?, v6)))
                .collect();
            if addresses.is_empty() {
                continue;
            }
            let mut found: Vec<String> = Vec::new();
            for (address, v6) in addresses {
                for id in candidates(facts, address, v6) {
                    if !found.contains(&id) {
                        found.push(id);
                    }
                }
            }
            out.push(Membership {
                interface: format!("/devices/{di}/interfaces/{ii}"),
                segment: (found.len() == 1).then(|| found[0].clone()),
                candidates: found,
            });
        }
    }
    out
}

/// An interface on a bus: one that belongs to a segment, with its addresses there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Tap {
    /// JSON Pointer to the interface (`/devices/0/interfaces/1`).
    pub interface: String,
    /// The segment's ID.
    pub segment: String,
    /// The host parts (H-1〜H-3) of the addresses in the segment's network: `ipv4`, then `ipv6`.
    /// Never empty.
    pub addresses: Vec<String>,
}

/// Every interface that belongs to a segment (spec.md §7), with its addresses there: the lines of
/// kind bus (layout B-4). The segment's network is that of the first segment with its ID.
pub fn taps(facts: &Value) -> Vec<Tap> {
    let segments = items(facts, "segments");
    let segment_ids = ids(facts, "segments");
    let mut out = Vec::new();
    for m in memberships(facts) {
        let Some(sid) = m.segment else { continue };
        let Some(&si) = segment_ids.get(sid.as_str()) else {
            continue;
        };
        let Some(iface) = facts.pointer(&m.interface) else {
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
                interface: m.interface,
                segment: sid,
                addresses,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn draft() -> Value {
        json!({
            "segments": [
                { "id": "a", "ipv4": "10.0.1.0/24", "ipv6": "2001:db8:1::/64" },
                { "id": "b", "ipv4": "10.0.2.0/24" },
                { "id": "c", "ipv4": "10.0.2.0/24" },
                { "id": "wide", "ipv4": "10.9.0.0/16" },
                { "id": "narrow", "ipv4": "10.9.9.0/24" },
                { "id": "six", "ipv6": "2001:db8:6::/64" },
                "not an object"
            ],
            "devices": [
                { "id": "d1", "interfaces": [
                    { "id": "one", "ipv4": "10.0.1.5/24", "ipv6": "2001:db8:1::5" },
                    { "id": "same", "ipv4": "10.0.2.7" },
                    { "id": "overlap", "ipv4": "10.9.9.1" },
                    { "id": "split", "ipv4": "10.0.1.6", "ipv6": "2001:db8:6::6" },
                    { "id": "none", "ipv4": "192.0.2.1/30" },
                    { "id": "bad", "ipv4": "10.0.1.01" },
                    { "id": "l2" }
                ]},
                { "interfaces": "none" },
                7
            ]
        })
    }

    #[test]
    fn an_interface_belongs_to_its_only_candidate() {
        let m = memberships(&draft());
        let seg = |i: usize| (m[i].segment.as_deref(), m[i].candidates.clone());
        assert_eq!(m.len(), 6, "{m:?}");
        assert_eq!(seg(0), (Some("a"), vec!["a".to_string()]));
        // Two segments with the same network, or overlapping ones, or ipv4 and ipv6 apart: none (M-3).
        assert_eq!(seg(1), (None, vec!["b".to_string(), "c".to_string()]));
        assert_eq!(
            seg(2),
            (None, vec!["wide".to_string(), "narrow".to_string()])
        );
        assert_eq!(seg(3), (None, vec!["a".to_string(), "six".to_string()]));
        // In no network, or not an address: none.
        assert_eq!(seg(4), (None, vec![]));
        assert_eq!(seg(5), (None, vec![]));
        assert_eq!(m[5].interface, "/devices/0/interfaces/5");
        assert_eq!(memberships(&json!(null)), vec![]);
    }

    #[test]
    fn taps_are_the_interfaces_that_belong() {
        assert_eq!(
            taps(&draft()),
            vec![Tap {
                interface: "/devices/0/interfaces/0".into(),
                segment: "a".into(),
                addresses: vec![".5".into(), "::5".into()],
            }]
        );
        assert_eq!(ids(&draft(), "segments").get("a"), Some(&0));
    }
}
