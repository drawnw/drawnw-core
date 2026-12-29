//! Semantic constraints from `docs/spec.md`, plus the checker's own warnings (`W-*`).
//!
//! Policy: when a reference is broken (R-*), rules that depend on the referenced
//! element (R-7, P-1, P-2, W-5, W-7) skip silently so one mistake does not cascade.
//! The same goes for an area hierarchy that is broken (R-8) or loops (A-1): R-7 needs it.

use std::collections::HashMap;

use drawnw_syntax::{escape, SpanMap};

use crate::diag::{rule, Diagnostic};
use crate::i18n::{Kind, Msg};
use crate::model::{Doc, Endpoint, LinkType};
use drawnw_model::cidr::{self, Cidr};

struct Ctx<'a> {
    spans: &'a SpanMap,
    out: Vec<Diagnostic>,
}

impl Ctx<'_> {
    fn emit(&mut self, rule: &'static str, pointer: String, msg: Msg) {
        let mut d = Diagnostic::error(rule, pointer, msg);
        d.span = self.spans.value(&d.pointer);
        self.out.push(d);
    }

    fn warn(&mut self, rule: &'static str, pointer: String, msg: Msg) {
        let mut d = Diagnostic::warning(rule, pointer, msg);
        d.span = self.spans.value(&d.pointer);
        self.out.push(d);
    }
}

/// ID → index of the first element with that ID. Also reports U-1.
fn index_ids<'d>(
    ctx: &mut Ctx,
    kind: Kind,
    ids: impl Iterator<Item = &'d str>,
) -> HashMap<&'d str, usize> {
    let mut map = HashMap::new();
    for (i, id) in ids.enumerate() {
        if let Some(&first_index) = map.get(id) {
            ctx.emit(
                rule::U1,
                format!("/{}/{i}/id", kind.key()),
                Msg::DuplicateId {
                    kind,
                    id: id.to_string(),
                    first_index,
                },
            );
        } else {
            map.insert(id, i);
        }
    }
    map
}

/// The area at `start` followed by all its ancestors (spec.md §6), or `None` when the
/// chain is broken by an unknown parent (R-8) or loops (A-1).
fn lineage<'d>(doc: &'d Doc, areas: &HashMap<&str, usize>, start: usize) -> Option<Vec<&'d str>> {
    let mut out = Vec::new();
    let mut i = start;
    loop {
        let area = &doc.areas[i];
        out.push(area.id.as_str());
        if out.len() > doc.areas.len() {
            return None;
        }
        match &area.parent {
            None => return Some(out),
            Some(p) => i = *areas.get(p.as_str())?,
        }
    }
}

/// A-1: reports each loop of `parent` once, at its member with the smallest index.
fn check_area_cycles(ctx: &mut Ctx, doc: &Doc, areas: &HashMap<&str, usize>) {
    const UNSEEN: u8 = 0;
    const ON_PATH: u8 = 1;
    const DONE: u8 = 2;
    let mut state = vec![UNSEEN; doc.areas.len()];
    for start in 0..doc.areas.len() {
        let mut path: Vec<usize> = Vec::new();
        let mut i = start;
        loop {
            match state[i] {
                DONE => break,
                ON_PATH => {
                    // The loop is path[pos..]; list it starting from its smallest index.
                    let pos = path.iter().position(|&x| x == i).unwrap_or(0);
                    let mut cycle = path[pos..].to_vec();
                    let at = (0..cycle.len()).min_by_key(|&k| cycle[k]).unwrap_or(0);
                    cycle.rotate_left(at);
                    let first = cycle[0];
                    cycle.push(first);
                    let ids: Vec<&str> = cycle.iter().map(|&k| doc.areas[k].id.as_str()).collect();
                    ctx.emit(
                        rule::A1,
                        format!("/areas/{first}/parent"),
                        Msg::AreaCycle {
                            area: doc.areas[first].id.clone(),
                            cycle: ids.join(" → "),
                        },
                    );
                    break;
                }
                _ => {}
            }
            state[i] = ON_PATH;
            path.push(i);
            match doc.areas[i].parent.as_deref().and_then(|p| areas.get(p)) {
                Some(&j) => i = j,
                None => break,
            }
        }
        for k in path {
            state[k] = DONE;
        }
    }
}

pub fn check(doc: &Doc, spans: &SpanMap) -> Vec<Diagnostic> {
    let mut ctx = Ctx {
        spans,
        out: Vec::new(),
    };
    let ctx = &mut ctx;

    // ---- U-1 / index ----
    let areas = index_ids(ctx, Kind::Areas, doc.areas.iter().map(|a| a.id.as_str()));
    let devices = index_ids(
        ctx,
        Kind::Devices,
        doc.devices.iter().map(|d| d.id.as_str()),
    );
    let clouds = index_ids(ctx, Kind::Clouds, doc.clouds.iter().map(|c| c.id.as_str()));
    let circuits = index_ids(
        ctx,
        Kind::Circuits,
        doc.circuits.iter().map(|c| c.id.as_str()),
    );
    let segments = index_ids(
        ctx,
        Kind::Segments,
        doc.segments.iter().map(|s| s.id.as_str()),
    );

    // ---- areas: R-8, A-1 ----
    for (ai, area) in doc.areas.iter().enumerate() {
        if let Some(parent) = &area.parent {
            if !areas.contains_key(parent.as_str()) {
                ctx.emit(
                    rule::R8,
                    format!("/areas/{ai}/parent"),
                    Msg::UnknownRef {
                        kind: Kind::Areas,
                        id: parent.clone(),
                    },
                );
            }
        }
    }
    check_area_cycles(ctx, doc, &areas);

    // ---- segments: R-2, W-2, W-4 ----
    // Network of each segment per family ([ipv4, ipv6]), used by W-5.
    let mut seg_nets: Vec<[Option<Cidr>; 2]> = Vec::with_capacity(doc.segments.len());
    for (si, seg) in doc.segments.iter().enumerate() {
        let mut nets = [None, None];
        for (fi, field, value) in [(0, "ipv4", &seg.ipv4), (1, "ipv6", &seg.ipv6)] {
            let Some(value) = value else { continue };
            let ptr = format!("/segments/{si}/{field}");
            match Cidr::parse(value, fi == 1) {
                None => ctx.warn(
                    rule::W2,
                    ptr,
                    Msg::InvalidCidr {
                        field,
                        value: value.clone(),
                    },
                ),
                Some(c) => {
                    let net = c.network();
                    if net != c {
                        ctx.warn(
                            rule::W4,
                            ptr,
                            Msg::SegmentHostBits {
                                value: value.clone(),
                                network: net.to_string(),
                            },
                        );
                    }
                    nets[fi] = Some(net);
                }
            }
        }
        seg_nets.push(nets);
        for (j, area) in seg.areas.iter().enumerate() {
            if !areas.contains_key(area.as_str()) {
                ctx.emit(
                    rule::R2,
                    format!("/segments/{si}/areas/{j}"),
                    Msg::UnknownRef {
                        kind: Kind::Areas,
                        id: area.clone(),
                    },
                );
            }
        }
    }

    // ---- devices: R-1, U-2, R-3, R-7, W-2, W-3, W-5 ----
    // Interface ID → index, per device. Built for U-2 and reused by W-1.
    let mut iface_ids: Vec<HashMap<&str, usize>> = Vec::with_capacity(doc.devices.len());
    for (di, dev) in doc.devices.iter().enumerate() {
        // The device's area and its ancestors, for R-7. None when the area is unknown (R-1)
        // or its hierarchy is broken (R-8 / A-1).
        let area_lineage = match areas.get(dev.area.as_str()) {
            Some(&a) => lineage(doc, &areas, a),
            None => {
                ctx.emit(
                    rule::R1,
                    format!("/devices/{di}/area"),
                    Msg::UnknownRef {
                        kind: Kind::Areas,
                        id: dev.area.clone(),
                    },
                );
                None
            }
        };
        let mut ids: HashMap<&str, usize> = HashMap::new();
        for (ii, iface) in dev.interfaces.iter().enumerate() {
            if let Some(&first_index) = ids.get(iface.id.as_str()) {
                ctx.emit(
                    rule::U2,
                    format!("/devices/{di}/interfaces/{ii}/id"),
                    Msg::DuplicateInterface {
                        device: dev.id.clone(),
                        id: iface.id.clone(),
                        first_index,
                    },
                );
            } else {
                ids.insert(&iface.id, ii);
            }
            // The interface's segments for W-5, looked up once for both families and only
            // when there is an address. None when one is unknown (R-3): the address may
            // belong to it, so W-5 is skipped.
            let iface_segs: Option<Vec<(&str, usize)>> =
                if iface.ipv4.is_some() || iface.ipv6.is_some() {
                    iface
                        .segments
                        .iter()
                        .map(|id| Some((id.as_str(), *segments.get(id.as_str())?)))
                        .collect()
                } else {
                    None
                };
            for (fi, field, value) in [(0, "ipv4", &iface.ipv4), (1, "ipv6", &iface.ipv6)] {
                let Some(value) = value else { continue };
                let ptr = format!("/devices/{di}/interfaces/{ii}/{field}");
                // The prefix length is optional on an interface. A link-local address
                // with a zone ID is reported as W-3 below rather than as W-2.
                let Some(addr) = Cidr::parse_interface(value, fi == 1) else {
                    ctx.warn(
                        rule::W2,
                        ptr,
                        Msg::InvalidInterfaceAddress {
                            field,
                            value: value.clone(),
                        },
                    );
                    continue;
                };
                if cidr::is_ipv6_link_local(addr) {
                    ctx.warn(
                        rule::W3,
                        ptr,
                        Msg::Ipv6LinkLocal {
                            value: value.clone(),
                        },
                    );
                    continue;
                }
                // W-5: only segments that record an address of this family take part.
                let Some(iface_segs) = &iface_segs else {
                    continue;
                };
                let nets: Vec<(&str, Cidr)> = iface_segs
                    .iter()
                    .filter_map(|&(id, s)| Some((id, seg_nets[s][fi]?)))
                    .collect();
                if !nets.is_empty() && !nets.iter().any(|(_, n)| n.contains(addr)) {
                    ctx.warn(
                        rule::W5,
                        ptr,
                        Msg::AddressOutsideSegments {
                            address: value.clone(),
                            segments: nets
                                .iter()
                                .map(|(id, n)| format!("{id}: {n}"))
                                .collect::<Vec<_>>()
                                .join(", "),
                        },
                    );
                }
            }
            for (j, seg_id) in iface.segments.iter().enumerate() {
                let ptr = format!("/devices/{di}/interfaces/{ii}/segments/{j}");
                match segments.get(seg_id.as_str()) {
                    None => ctx.emit(
                        rule::R3,
                        ptr,
                        Msg::UnknownRef {
                            kind: Kind::Segments,
                            id: seg_id.clone(),
                        },
                    ),
                    Some(&s) => {
                        let Some(lineage) = &area_lineage else {
                            continue;
                        };
                        let seg_areas = &doc.segments[s].areas;
                        if !seg_areas.iter().any(|a| lineage.contains(&a.as_str())) {
                            ctx.emit(
                                rule::R7,
                                ptr,
                                Msg::SegmentAreaMismatch {
                                    device: dev.id.clone(),
                                    area: dev.area.clone(),
                                    segment: seg_id.clone(),
                                },
                            );
                        }
                    }
                }
            }
        }
        iface_ids.push(ids);
    }

    // ---- links ----
    // P-1: (device, interface) → first cable/carrier link using it.
    let mut used_ports: HashMap<(&str, &str), usize> = HashMap::new();
    // P-2: circuit → first link using it.
    let mut used_circuits: HashMap<&str, usize> = HashMap::new();

    for (li, link) in doc.links.iter().enumerate() {
        let base = format!("/links/{li}");
        let ty = link.link_type;
        let eps = &link.endpoints; // exactly 2, guaranteed by the schema

        // Per-endpoint rules look at each distinct endpoint once: two identical endpoints
        // are one mistake (reported as L-1), not two.
        let distinct = if eps[0] == eps[1] {
            &eps[..1]
        } else {
            &eps[..]
        };

        // R-4 / R-5 / W-1
        for (ei, ep) in distinct.iter().enumerate() {
            match ep {
                Endpoint::Device { device, interface } => match devices.get(device.as_str()) {
                    None => ctx.emit(
                        rule::R4,
                        format!("{base}/endpoints/{ei}/device"),
                        Msg::UnknownRef {
                            kind: Kind::Devices,
                            id: device.clone(),
                        },
                    ),
                    // W-1: the spec allows undeclared interface IDs, but when a device
                    // declares its interfaces, an ID outside that list is most likely a typo.
                    Some(&di) => {
                        let declared = &iface_ids[di];
                        if !declared.is_empty() && !declared.contains_key(interface.as_str()) {
                            ctx.warn(
                                rule::W1,
                                format!("{base}/endpoints/{ei}/interface"),
                                Msg::UndeclaredInterface {
                                    device: device.clone(),
                                    interface: interface.clone(),
                                },
                            );
                        }
                    }
                },
                Endpoint::Cloud { cloud } if !clouds.contains_key(cloud.as_str()) => ctx.emit(
                    rule::R5,
                    format!("{base}/endpoints/{ei}/cloud"),
                    Msg::UnknownRef {
                        kind: Kind::Clouds,
                        id: cloud.clone(),
                    },
                ),
                _ => {}
            }
        }

        // L-1 (unknown/unknown and none/none are L-5's job)
        if eps[0] == eps[1] && !eps[0].is_placeholder() {
            ctx.emit(rule::L1, format!("{base}/endpoints/1"), Msg::SameEndpoints);
        }

        // L-5: anything involving { unknown: true } / { none: true }
        if ty != LinkType::Cable {
            for (ei, ep) in distinct.iter().enumerate() {
                let link_type = ty.as_str().into();
                let msg = match ep {
                    Endpoint::Unknown { .. } => Msg::UnknownNotCable { link_type },
                    Endpoint::None { .. } => Msg::NoneNotCable { link_type },
                    _ => continue,
                };
                ctx.emit(rule::L5, format!("{base}/endpoints/{ei}"), msg);
            }
        } else if eps.iter().all(Endpoint::is_placeholder) {
            ctx.emit(
                rule::L5,
                format!("{base}/endpoints"),
                Msg::PlaceholderBothSides,
            );
        }

        // L-2 / L-3 / L-4: endpoint kinds per type. The same cloud on both sides is already
        // L-1; report it once.
        let clouds_at: Vec<usize> = if eps[0] == eps[1] {
            Vec::new()
        } else {
            (0..eps.len())
                .filter(|&i| matches!(eps[i], Endpoint::Cloud { .. }))
                .collect()
        };
        match ty {
            LinkType::Cable => {
                for &ei in &clouds_at {
                    ctx.emit(
                        rule::L2,
                        format!("{base}/endpoints/{ei}"),
                        Msg::CloudInCable,
                    );
                }
            }
            LinkType::Wireless => {
                for &ei in &clouds_at {
                    ctx.emit(
                        rule::L3,
                        format!("{base}/endpoints/{ei}"),
                        Msg::CloudInWireless,
                    );
                }
            }
            LinkType::Carrier => {
                if clouds_at.len() == eps.len() {
                    ctx.emit(
                        rule::L4,
                        format!("{base}/endpoints"),
                        Msg::CarrierWithoutDevice,
                    );
                }
            }
        }

        // W-7: a cable between two ports of one known device (the same port is L-1).
        // Skipped when the device is unknown (R-4) so that one mistake does not cascade.
        if ty == LinkType::Cable {
            if let (
                Endpoint::Device {
                    device: a,
                    interface: ai,
                },
                Endpoint::Device {
                    device: b,
                    interface: bi,
                },
            ) = (&eps[0], &eps[1])
            {
                if a == b && ai != bi && devices.contains_key(a.as_str()) {
                    ctx.warn(
                        rule::W7,
                        format!("{base}/endpoints/1/device"),
                        Msg::CableSameDevice { device: a.clone() },
                    );
                }
            }
        }

        // F-1 / R-6 / P-2 / W-6
        match (ty, &link.circuit) {
            (LinkType::Carrier, None) => {
                ctx.emit(rule::F1, format!("{base}/type"), Msg::CarrierMissingCircuit)
            }
            (LinkType::Carrier, Some(c)) => {
                if let Some(&ci) = circuits.get(c.as_str()) {
                    if doc.circuits[ci].status.as_deref() == Some("decommissioned") {
                        ctx.warn(
                            rule::W6,
                            format!("{base}/circuit"),
                            Msg::DecommissionedCircuit { circuit: c.clone() },
                        );
                    }
                    // P-2 (only known circuits; an unknown one is R-6's job)
                    if let Some(&first_link) = used_circuits.get(c.as_str()) {
                        ctx.emit(
                            rule::P2,
                            format!("{base}/circuit"),
                            Msg::CircuitReused {
                                circuit: c.clone(),
                                first_link,
                            },
                        );
                    } else {
                        used_circuits.insert(c, li);
                    }
                } else {
                    ctx.emit(
                        rule::R6,
                        format!("{base}/circuit"),
                        Msg::UnknownRef {
                            kind: Kind::Circuits,
                            id: c.clone(),
                        },
                    );
                }
            }
            (_, Some(_)) => ctx.emit(
                rule::F1,
                format!("{base}/circuit"),
                Msg::CircuitNotAllowed {
                    link_type: ty.as_str().into(),
                },
            ),
            (_, None) => {}
        }

        // F-2
        if ty != LinkType::Cable {
            for (field, value) in [
                ("label", &link.label),
                ("speed", &link.speed),
                ("media", &link.media),
            ] {
                if value.is_some() {
                    ctx.emit(
                        rule::F2,
                        format!("{base}/{}", escape(field)),
                        Msg::CableOnlyField {
                            field,
                            link_type: ty.as_str().into(),
                        },
                    );
                }
            }
        }

        // F-3 (on other types, speed is already F-2 and the endpoint L-5)
        if ty == LinkType::Cable
            && link.speed.is_some()
            && eps.iter().any(|ep| matches!(ep, Endpoint::None { .. }))
        {
            ctx.emit(rule::F3, format!("{base}/speed"), Msg::SpeedWithNone);
        }

        // P-1 (wireless is exempt; same-link reuse is L-1's job, unknown devices R-4's)
        if ty != LinkType::Wireless {
            for (ei, ep) in distinct.iter().enumerate() {
                let Endpoint::Device { device, interface } = ep else {
                    continue;
                };
                if !devices.contains_key(device.as_str()) {
                    continue;
                }
                let key = (device.as_str(), interface.as_str());
                if let Some(&first_link) = used_ports.get(&key) {
                    ctx.emit(
                        rule::P1,
                        format!("{base}/endpoints/{ei}"),
                        Msg::InterfaceReused {
                            device: device.clone(),
                            interface: interface.clone(),
                            first_link,
                        },
                    );
                } else {
                    used_ports.insert(key, li);
                }
            }
        }
    }

    std::mem::take(&mut ctx.out)
}
