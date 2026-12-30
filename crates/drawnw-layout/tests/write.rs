//! Writing and editing drawnw-layout files with `applyEdits` (drawnw-edit) and [`SHAPE`].

use drawnw_edit::{apply_edits_with, Edit};
use drawnw_layout::SHAPE;
use drawnw_syntax::load;
use serde_json::{json, Value};

/// The spec's examples, with LF line ends whatever the checkout's (Windows: CRLF).
fn diagram() -> String {
    include_str!("fixtures/valid/reference_diagram.drawnw-layout.yaml").replace("\r\n", "\n")
}

fn bus() -> String {
    include_str!("fixtures/valid/reference_bus.drawnw-layout.yaml").replace("\r\n", "\n")
}

fn edit(src: &str, edits: &[Edit]) -> String {
    apply_edits_with(src, edits, |_| &SHAPE).unwrap().src
}

fn set(pointer: &str, value: Value) -> Edit {
    Edit::Set {
        pointer: pointer.into(),
        value,
    }
}

#[test]
fn writes_a_new_view_as_the_drawer_did() {
    let out = edit(
        "drawnwLayout: \"0.3.0\"\n",
        &[
            set("/title", json!("本社 物理構成図")),
            set("/kind", json!("diagram")),
            set("/source", json!("network.drawnw.yaml")),
            set(
                "/show",
                json!({ "links": ["cable", "carrier"], "segments": ["hq-staff"], "include": { "areas": ["hq"] }, "exclude": { "roles": ["client"] } }),
            ),
            set(
                "/layout",
                json!([
                    { "row": 0, "column": 0, "area": "hq" },
                    { "unknown": { "interface": "port24", "device": "hq-floor01" }, "row": 1, "column": 0 }
                ]),
            ),
        ],
    );
    assert_eq!(
        out,
        "drawnwLayout: \"0.3.0\"
source: network.drawnw.yaml
kind: diagram
title: 本社 物理構成図
show:
  include: { areas: [ hq ] }
  exclude: { roles: [ client ] }
  segments: [ hq-staff ]
  links: [ cable, carrier ]

layout:
  - { area: hq, row: 0, column: 0 }
  - { unknown: { device: hq-floor01, interface: port24 }, row: 1, column: 0 }
"
    );
    // The version stays quoted when set.
    assert_eq!(
        edit(&out, &[set("/drawnwLayout", json!("0.3.1"))])
            .lines()
            .next(),
        Some("drawnwLayout: \"0.3.1\"")
    );
}

#[test]
fn moves_a_cell_keeping_the_comments() {
    let out = edit(
        &diagram(),
        &[
            set("/layout/4/row", json!(2)),
            Edit::Insert {
                pointer: "/layout/-".into(),
                value: json!({ "device": "hq-sw02", "row": 3, "column": 0 }),
            },
        ],
    );
    assert_eq!(
        out,
        diagram()
            .replace(
                "{ device: hq-core01, row: 1, column: 0 }",
                "{ device: hq-core01, row: 2, column: 0 }"
            )
            .replace(
                "port23 }, row: 1, column: 1 }\n",
                "port23 }, row: 1, column: 1 }\n  - { device: hq-sw02, row: 3, column: 0 }\n"
            )
    );
}

fn pointers(v: &Value, at: String, out: &mut Vec<(String, Value)>) {
    out.push((at.clone(), v.clone()));
    match v {
        Value::Array(a) => a
            .iter()
            .enumerate()
            .for_each(|(i, x)| pointers(x, format!("{at}/{i}"), out)),
        Value::Object(m) => m
            .iter()
            .for_each(|(k, x)| pointers(x, format!("{at}/{}", drawnw_syntax::escape(k)), out)),
        _ => {}
    }
}

fn comment_lines(s: &str) -> Vec<&str> {
    s.lines()
        .filter(|l| l.trim_start().starts_with('#'))
        .collect()
}

/// Every kind of edit at every place of the spec's examples reads back right and keeps the
/// comments (in lines of their own, inside `layout`).
#[test]
fn every_edit_reads_back_and_keeps_comments() {
    for src in [diagram(), bus()] {
        let src = &format!("# top\n{src}# bottom\n");
        let value = load(src).unwrap().value;
        let mut all = Vec::new();
        pointers(&value, String::new(), &mut all);
        let mut edits = Vec::new();
        for (p, v) in &all {
            if p.is_empty() {
                continue;
            }
            match v {
                Value::Array(_) => {
                    edits.push(Edit::Insert {
                        pointer: format!("{p}/0"),
                        value: json!({ "device": "new", "row": 0, "column": 9 }),
                    });
                    edits.push(Edit::Insert {
                        pointer: format!("{p}/-"),
                        value: json!("new"),
                    });
                }
                Value::Object(_) => edits.push(set(&format!("{p}/column"), json!(7))),
                _ => {}
            }
            edits.push(set(p, json!("changed value")));
            edits.push(Edit::Remove { pointer: p.clone() });
        }
        for e in &edits {
            let out = apply_edits_with(src, std::slice::from_ref(e), |_| &SHAPE)
                .unwrap_or_else(|err| panic!("{e:?}: {err:?}"));
            assert_eq!(load(&out.src).unwrap().value, out.value, "{e:?}");
            // The comments are inside `layout`: replacing or removing it takes them along.
            if matches!(e, Edit::Set { pointer, .. } | Edit::Remove { pointer } if pointer == "/layout")
            {
                continue;
            }
            assert_eq!(
                comment_lines(&out.src),
                comment_lines(src),
                "{e:?}\n{}",
                out.src
            );
        }
        assert!(edits.len() > 50, "{}", edits.len());
    }
}
