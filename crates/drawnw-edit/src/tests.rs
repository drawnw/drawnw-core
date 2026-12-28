use serde_json::{json, Value};

use super::*;

thread_local! {
    /// Edits that could not be made in place (an enclosing value was rewritten).
    pub(crate) static REWRITES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn set(p: &str, v: Value) -> Edit {
    Edit::Set {
        pointer: p.into(),
        value: v,
    }
}
fn insert(p: &str, v: Value) -> Edit {
    Edit::Insert {
        pointer: p.into(),
        value: v,
    }
}
fn remove(p: &str) -> Edit {
    Edit::Remove { pointer: p.into() }
}

fn applied(src: &str, edits: &[Edit]) -> String {
    apply_edits(src, edits)
        .unwrap_or_else(|e| panic!("{e:?}"))
        .src
}

const DOC: &str = r#"drawnw: "0.3.0"  # version
network:
  id: sample   # the network
  name: サンプル

# Areas
areas:
  - id: hq     # head office
    name: 本社

devices:
  # core
  - id: hq-core01
    area: hq
    role: l3switch
    interfaces:
      - id: port1
        segments: [ staff ]   # trunk
  - id: hq-sw01  # floor
    area: hq

links:
  - type: cable
    endpoints:
      - { device: hq-core01, interface: port1 }
      - { unknown: true }
"#;

#[test]
fn a_scalar_is_replaced_in_place() {
    let out = applied(DOC, &[set("/devices/1/area", json!("br01"))]);
    assert_eq!(
        out,
        DOC.replace(
            "  - id: hq-sw01  # floor\n    area: hq",
            "  - id: hq-sw01  # floor\n    area: br01"
        )
    );
    let out = applied(DOC, &[set("/network/name", json!("true"))]);
    assert!(out.contains("  name: \"true\"\n"), "{out}");
}

#[test]
fn the_version_stays_quoted() {
    let out = applied(DOC, &[set("/drawnw", json!("0.3.1"))]);
    assert!(out.starts_with("drawnw: \"0.3.1\"  # version\n"), "{out}");
}

#[test]
fn a_new_key_goes_to_its_place_in_the_reference_order() {
    // name comes after id and before area.
    let out = applied(DOC, &[set("/devices/1/name", json!("フロア"))]);
    assert!(
        out.contains("  - id: hq-sw01  # floor\n    name: フロア\n    area: hq\n"),
        "{out}"
    );
    // description comes last.
    let out = applied(DOC, &[set("/areas/0/description", json!("x"))]);
    assert!(
        out.contains("    name: 本社\n    description: x\n"),
        "{out}"
    );
}

#[test]
fn a_device_is_appended_in_the_reference_layout() {
    let out = applied(
        DOC,
        &[insert(
            "/devices/-",
            json!({"role": "router", "id": "r1", "area": "hq"}),
        )],
    );
    assert!(
        out.contains("    area: hq\n  - id: r1\n    area: hq\n    role: router\n\nlinks:"),
        "{out}"
    );
}

#[test]
fn a_link_is_appended_with_inline_endpoints() {
    let link = json!({"type": "cable", "endpoints": [{"device": "r1", "interface": "if-1"}, {"none": true}]});
    let out = applied(DOC, &[insert("/links/-", link)]);
    assert!(
        out.ends_with("      - { unknown: true }\n  - type: cable\n    endpoints:\n      - { device: r1, interface: if-1 }\n      - { none: true }\n"),
        "{out}"
    );
}

#[test]
fn an_interface_is_declared_on_a_device_without_interfaces() {
    let out = applied(
        DOC,
        &[set("/devices/1/interfaces", json!([{"id": "if-1"}]))],
    );
    assert!(
        out.contains("    area: hq\n    interfaces:\n      - id: if-1\n\nlinks:"),
        "{out}"
    );
}

#[test]
fn a_segment_is_added_to_an_inline_list() {
    let out = applied(
        DOC,
        &[insert("/devices/0/interfaces/0/segments/-", json!("guest"))],
    );
    assert!(
        out.contains("        segments: [ staff, guest ]   # trunk\n"),
        "{out}"
    );
}

#[test]
fn a_new_top_level_array_gets_a_blank_line() {
    let out = applied(DOC, &[set("/clouds", json!([{"id": "isp"}]))]);
    assert!(
        out.contains("    area: hq\n\nclouds:\n  - id: isp\n\nlinks:"),
        "{out}"
    );
}

#[test]
fn removing_keeps_the_comments_around() {
    // A device and the links to it, highest index first (as the drawer does).
    let out = applied(DOC, &[remove("/links/0"), remove("/devices/0")]);
    assert!(
        out.contains("devices:\n  # core\n  - id: hq-sw01  # floor\n    area: hq\n"),
        "{out}"
    );
    assert!(out.contains("links: []\n"), "{out}");
    assert!(
        out.contains("# Areas\n") && out.contains("# version"),
        "{out}"
    );
}

#[test]
fn removing_the_first_key_of_an_item_pulls_the_next_one_up() {
    let out = applied(DOC, &[remove("/devices/1/id")]);
    assert!(out.contains("  - area: hq\n\nlinks:"), "{out}");
}

#[test]
fn removing_an_inline_item() {
    let out = applied(DOC, &[remove("/links/0/endpoints/1/unknown")]);
    assert!(out.contains("      - {}\n"), "{out}");
    let out = applied(DOC, &[remove("/devices/0/interfaces/0/segments/0")]);
    assert!(out.contains("        segments: []   # trunk\n"), "{out}");
}

#[test]
fn renaming_an_id_and_its_references() {
    let out = applied(
        DOC,
        &[
            set("/devices/0/id", json!("core1")),
            set("/links/0/endpoints/0/device", json!("core1")),
        ],
    );
    assert!(out.contains("  - id: core1\n"), "{out}");
    assert!(
        out.contains("      - { device: core1, interface: port1 }\n"),
        "{out}"
    );
    assert_eq!(out.lines().count(), DOC.lines().count());
}

#[test]
fn edits_are_all_or_nothing() {
    let err = apply_edits(
        DOC,
        &[
            set("/devices/0/area", json!("x")),
            set("/devices/9/area", json!("y")),
        ],
    )
    .unwrap_err();
    assert_eq!(
        err,
        ApplyError::Edit {
            index: 1,
            pointer: "/devices/9/area".into(),
            reason: Reason::NotFound
        }
    );
}

#[test]
fn unreadable_text_is_not_edited() {
    assert!(matches!(
        apply_edits("a: [1, 2\n", &[]),
        Err(ApplyError::Syntax(_))
    ));
    assert!(matches!(
        apply_edits("a: &x 1\n", &[]),
        Err(ApplyError::Syntax(_))
    ));
}

#[test]
fn a_bom_is_kept() {
    let out = applied("\u{feff}a: 1\n", &[set("/a", json!(2))]);
    assert_eq!(out, "\u{feff}a: 2\n");
}

#[test]
fn an_empty_mapping_is_written_anew() {
    let out = applied(
        "drawnw: \"0.3.0\"\nnetwork: {}\n",
        &[set("/network/id", json!("n"))],
    );
    assert_eq!(out, "drawnw: \"0.3.0\"\nnetwork:\n  id: n\n");
}

/// Every pointer in `v`, with the value there.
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

/// Every kind of edit at every place of the reference example (with comments added).
#[test]
fn every_edit_reads_back_and_keeps_comments() {
    // The checkout may have CRLF (Windows); test LF and CRLF alike.
    let src = include_str!("../../drawnw-check/tests/fixtures/valid/reference_example.yaml")
        .replace("\r\n", "\n");
    let src = format!("# top\n{src}# bottom\n");
    every_edit(&src);
    every_edit(&src.replace('\n', "\r\n"));
}

fn every_edit(src: &str) {
    let crlf = src.contains('\r');
    let value = load(src).unwrap().value;
    let mut all = Vec::new();
    pointers(&value, String::new(), &mut all);
    let mut edits = Vec::new();
    for (p, v) in &all {
        if p.is_empty() {
            continue;
        }
        match v {
            Value::Array(a) => {
                edits.push(insert(&format!("{p}/0"), json!("new")));
                edits.push(insert(&format!("{p}/-"), json!({"id": "new"})));
                if a.len() > 1 {
                    edits.push(insert(&format!("{p}/1"), json!({"id": "x", "name": "y"})));
                }
            }
            Value::Object(_) => edits.push(set(&format!("{p}/description"), json!("新しい説明"))),
            _ => {}
        }
        edits.push(set(p, json!("changed value")));
        edits.push(remove(p));
    }
    REWRITES.with(|n| n.set(0));
    for e in &edits {
        let out = apply_edits(src, std::slice::from_ref(e))
            .unwrap_or_else(|err| panic!("{e:?}: {err:?}"));
        assert_eq!(out.value, json::apply(&value, e).unwrap(), "{e:?}");
        // Comments are only in standalone lines here, never inside an edited value.
        assert_eq!(
            comment_lines(&out.src),
            comment_lines(src),
            "{e:?}\n{}",
            out.src
        );
        if crlf {
            assert!(
                !out.src.replace("\r\n", "").contains('\n'),
                "{e:?}: LF in\n{}",
                out.src
            );
        }
    }
    eprintln!(
        "{} edits, {} rewritten",
        edits.len(),
        REWRITES.with(|n| n.get())
    );
}

const MESSY: &str = "# a hand-written file
drawnw: '0.3.0'
network: {id: n, name: \"ネット\"}   # inline
areas:
- id: hq    # indentless
  name: 本社
-   id: br
    description: |
      two
      lines
# comment between keys
devices:
    -   id: d1
        interfaces:
        -   id: 'p1'   # quoted
            segments: [a,b]
        -   {id: p2, segments: []}
    - {id: d2, area: hq}
links: [{type: cable, endpoints: [{device: d1, interface: p1}, {unknown: true}]}]
segments:
  - id: a
    areas: [hq]
  - id: b
    areas:
      - hq
";

fn sweep(src: &str) -> (usize, usize) {
    let value = load(src).unwrap().value;
    let mut all = Vec::new();
    pointers(&value, String::new(), &mut all);
    let mut edits = Vec::new();
    for (p, v) in &all {
        if p.is_empty() {
            continue;
        }
        match v {
            Value::Array(a) => {
                edits.push(insert(&format!("{p}/0"), json!("new")));
                edits.push(insert(
                    &format!("{p}/-"),
                    json!({"id": "new", "segments": ["s"]}),
                ));
                if a.len() > 1 {
                    edits.push(insert(&format!("{p}/1"), json!([1, "two"])));
                }
            }
            Value::Object(_) => {
                edits.push(set(&format!("{p}/description"), json!("a: b # c")));
                edits.push(set(&format!("{p}/id"), json!({"x": [1]})));
            }
            _ => {}
        }
        edits.push(set(p, json!("changed")));
        edits.push(set(p, json!([])));
        edits.push(set(p, json!({"k": {"v": [true, null]}})));
        edits.push(remove(p));
    }
    REWRITES.with(|n| n.set(0));
    for e in &edits {
        let out = apply_edits(src, std::slice::from_ref(e))
            .unwrap_or_else(|err| panic!("{e:?}: {err:?}\n{src}"));
        assert_eq!(out.value, json::apply(&value, e).unwrap(), "{e:?}");
    }
    (edits.len(), REWRITES.with(|n| n.get()))
}

#[test]
fn every_edit_reads_back_in_odd_layouts() {
    let (n, rewritten) = sweep(MESSY);
    eprintln!("messy: {n} edits, {rewritten} rewritten");
    let (n, rewritten) = sweep(DOC);
    eprintln!("doc: {n} edits, {rewritten} rewritten");
}

#[test]
fn every_edit_reads_back_in_the_checker_fixtures() {
    let dir = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../drawnw-check/tests/fixtures"
    );
    let (mut total, mut rewritten) = (0, 0);
    for sub in ["valid", "invalid", "warning"] {
        for f in std::fs::read_dir(format!("{dir}/{sub}")).unwrap() {
            let src = std::fs::read_to_string(f.unwrap().path()).unwrap();
            if load(&src).is_err() {
                continue;
            }
            let (n, r) = sweep(&src);
            total += n;
            rewritten += r;
        }
    }
    eprintln!("fixtures: {total} edits, {rewritten} rewritten");
}

#[test]
fn keeps_crlf_line_ends() {
    let src = "drawnw: \"0.3.0\"\r\n# c\r\nnetwork:\r\n  id: n\r\n";
    let out = apply_edits(src, &[set("/network/name", json!("名前"))]).unwrap();
    assert_eq!(
        out.src,
        "drawnw: \"0.3.0\"\r\n# c\r\nnetwork:\r\n  id: n\r\n  name: 名前\r\n"
    );
    // Mixed line ends are left as they are.
    let mixed = "drawnw: \"0.3.0\"\r\nnetwork:\n  id: n\n";
    let out = apply_edits(mixed, &[set("/network/id", json!("m"))]).unwrap();
    assert_eq!(out.value["network"]["id"], "m");
}
