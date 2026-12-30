//! How new values of a drawnw-layout file are written, as in the spec's examples (and as the
//! drawer wrote them): items in the reference's order, filters and cells inline.

use drawnw_edit::{Child, Shape, NONE};

const INLINE: Child = Child::Seq {
    items: &NONE,
    flow: true,
    flow_items: false,
};

static FILTER: Shape = Shape {
    order: &["roles", "areas", "devices", "clouds"],
    quoted: &[],
    children: &[
        ("roles", INLINE),
        ("areas", INLINE),
        ("devices", INLINE),
        ("clouds", INLINE),
    ],
};

static SHOW: Shape = Shape {
    order: &["include", "exclude", "segments", "links"],
    quoted: &[],
    children: &[
        ("include", Child::FlowMap(&FILTER)),
        ("exclude", Child::FlowMap(&FILTER)),
        ("segments", INLINE),
        ("links", INLINE),
    ],
};

static OTHER_END: Shape = Shape {
    order: &["device", "interface"],
    quoted: &[],
    children: &[],
};

static CELL: Shape = Shape {
    order: &[
        "area", "device", "cloud", "segment", "unknown", "none", "row", "column",
    ],
    quoted: &[],
    children: &[
        ("unknown", Child::FlowMap(&OTHER_END)),
        ("none", Child::FlowMap(&OTHER_END)),
    ],
};

/// A drawnw-layout file (layout/reference.md).
pub static SHAPE: Shape = Shape {
    order: &["drawnwLayout", "source", "kind", "title", "show", "layout"],
    quoted: &["drawnwLayout"],
    children: &[
        ("show", Child::Map(&SHOW)),
        (
            "layout",
            Child::Seq {
                items: &CELL,
                flow: false,
                flow_items: true,
            },
        ),
    ],
};
