//! drawnw-layout files (`check_layout`), with the fixtures of `crates/drawnw-layout/tests/fixtures`:
//!
//! - `valid/*.yaml` report nothing, matched with the drawnw reference example
//!   (`network.drawnw.yaml` in the layout reference)
//! - `invalid/*.yaml` and `warning/*.yaml` start with `# expect: RULE, ...`: the sorted rules reported

use std::fs;
use std::path::{Path, PathBuf};

use drawnw_check::{check_layout, Lang, Severity};

const FACTS: &str = include_str!("fixtures/valid/reference_example.yaml");

fn files(dir: &str) -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../drawnw-layout/tests/fixtures")
        .join(dir);
    let mut out: Vec<PathBuf> = fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "yaml"))
        .collect();
    out.sort();
    assert!(!out.is_empty(), "no fixtures in {}", dir.display());
    out
}

#[test]
fn valid_views_report_nothing() {
    for path in files("valid") {
        let src = fs::read_to_string(&path).unwrap();
        let report = check_layout(&src, Some(FACTS));
        let got: Vec<String> = report
            .to_rendered(Lang::En)
            .into_iter()
            .map(|d| format!("{} {} {}", d.rule, d.pointer, d.message))
            .collect();
        assert!(got.is_empty(), "{}: {got:#?}", path.display());
    }
}

#[test]
fn invalid_and_warning_views_report_the_expected_rules() {
    for (dir, warnings_only) in [("invalid", false), ("warning", true)] {
        for path in files(dir) {
            let src = fs::read_to_string(&path).unwrap();
            let header = src.lines().next().unwrap_or_default();
            let mut expected: Vec<&str> = header
                .strip_prefix("# expect:")
                .unwrap_or_else(|| panic!("{} lacks an `# expect:` header", path.display()))
                .split(',')
                .map(str::trim)
                .collect();
            expected.sort();
            let report = check_layout(&src, Some(FACTS));
            let mut got: Vec<&str> = report.diagnostics.iter().map(|d| d.rule).collect();
            got.sort();
            assert_eq!(got, expected, "{}", path.display());
            if warnings_only {
                assert!(report
                    .diagnostics
                    .iter()
                    .all(|d| d.severity == Severity::Warning));
            }
            let name = path.file_name().unwrap().to_string_lossy().to_string();
            assert!(
                name.starts_with(&format!("{}_", expected[0])),
                "{name}: named after its first rule"
            );
        }
    }
}

#[test]
fn without_the_facts_only_the_schema_is_checked() {
    let src = fs::read_to_string(files("warning")[1].clone()).unwrap();
    assert!(check_layout(&src, None).diagnostics.is_empty());
    // Facts that cannot be read are not matched either.
    assert!(check_layout(&src, Some("a: [")).diagnostics.is_empty());
}

#[test]
fn messages_say_what_to_write() {
    let src = "drawnwLayout: 0.3\nsource: n.yaml\nkind: diagram\ntitle: T\nlayout:\n  - { device: d, row: 0, column: 0 }\n  - { device: d, row: 0, column: 1 }\n";
    let msgs: Vec<String> = check_layout(src, Some("drawnw: \"0.3.0\"\nnetwork: { id: n }\n"))
        .to_rendered(Lang::Ja)
        .into_iter()
        .map(|d| format!("{} {} {}", d.rule, d.pointer, d.message))
        .collect();
    assert_eq!(msgs.len(), 3, "{msgs:#?}");
    assert!(
        msgs[0].starts_with("SCHEMA /drawnwLayout ") && msgs[0].contains("\"0.3.0\""),
        "{}",
        msgs[0]
    );
    assert!(
        msgs[1].starts_with("LW-2 /layout/0 device: d は drawnw ファイルにない"),
        "{}",
        msgs[1]
    );
    assert!(
        msgs[2].starts_with("LW-1 /layout/1 device: d の cell が重なっています。layout[0]"),
        "{}",
        msgs[2]
    );
    let old = check_layout(
        "drawnwLayout: \"0.2.1\"\nsource: n\nkind: bus\ntitle: T\n",
        None,
    );
    assert!(old.to_rendered(Lang::Ja)[0].message.contains("0.3 の版"));
    let cell = check_layout("drawnwLayout: \"0.3.0\"\nsource: n\nkind: bus\ntitle: T\nlayout:\n  - { row: 0, column: 0 }\n", None);
    assert!(cell.to_rendered(Lang::En)[0]
        .message
        .contains("exactly one element"));
}
