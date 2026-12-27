//! Fixture-driven tests.
//!
//! - `fixtures/valid/*.yaml` must produce no errors. Warnings (`W-*`) are notices and are allowed.
//! - `fixtures/invalid/*.yaml` start with `# expect: RULE, RULE, ...`; the sorted list of
//!   reported rule IDs (errors and warnings) must match exactly.
//! - `fixtures/warning/*.yaml` use the same `# expect:` header and must produce warnings only.

use std::fs;
use std::path::{Path, PathBuf};

use drawnw_check::{check, render, Lang, Severity};

fn yaml_files(dir: &str) -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(dir);
    let mut files: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "yaml"))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no fixtures in {}", dir.display());
    files
}

fn dump(path: &Path, src: &str) -> String {
    let report = check(src);
    render::report(
        &report,
        src,
        &path.display().to_string(),
        Lang::En,
        render::Style::default(),
    )
}

#[test]
fn valid_fixtures_pass() {
    for path in yaml_files("valid") {
        let src = fs::read_to_string(&path).unwrap();
        let report = check(&src);
        assert!(
            report.is_ok(),
            "{} should have no errors:\n{}",
            path.display(),
            dump(&path, &src)
        );
    }
}

#[test]
fn invalid_fixtures_report_expected_rules() {
    assert_expected_rules("invalid");
}

#[test]
fn warning_fixtures_report_expected_warnings_only() {
    assert_expected_rules("warning");
    for path in yaml_files("warning") {
        let report = check(&fs::read_to_string(&path).unwrap());
        assert!(
            report
                .diagnostics
                .iter()
                .all(|d| d.severity == Severity::Warning),
            "{}: warning fixtures must not produce errors",
            path.display()
        );
    }
}

/// Every fixture in `dir` reports exactly the rules listed in its `# expect:` header.
fn assert_expected_rules(dir: &str) {
    for path in yaml_files(dir) {
        let src = fs::read_to_string(&path).unwrap();
        let header = src.lines().next().unwrap_or_default();
        let expected = header
            .strip_prefix("# expect:")
            .unwrap_or_else(|| panic!("{} lacks an `# expect:` header", path.display()));
        let mut expected: Vec<&str> = expected.split(',').map(str::trim).collect();
        expected.sort();

        let report = check(&src);
        let mut actual: Vec<&str> = report.diagnostics.iter().map(|d| d.rule).collect();
        actual.sort();
        assert_eq!(
            actual,
            expected,
            "{}:\n{}",
            path.display(),
            dump(&path, &src)
        );

        for d in &report.diagnostics {
            assert!(
                d.span.is_some(),
                "{}: diagnostic without span: {d:?}",
                path.display()
            );
            for lang in [Lang::En, Lang::Ja] {
                assert!(!d.message(lang).is_empty());
            }
        }
    }
}

#[test]
fn file_name_prefix_matches_first_expected_rule() {
    for path in yaml_files("invalid")
        .into_iter()
        .chain(yaml_files("warning"))
    {
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        let prefix = name.split('_').next().unwrap();
        let src = fs::read_to_string(&path).unwrap();
        let first = src
            .lines()
            .next()
            .and_then(|l| l.strip_prefix("# expect:"))
            .and_then(|l| l.split(',').next())
            .map(str::trim);
        assert_eq!(
            first,
            Some(prefix),
            "{name}: file name prefix {prefix} must be the first expected rule"
        );
    }
}

#[test]
fn human_output_points_at_the_value() {
    let src = "drawnw: \"0.3.0\"\nnetwork: { id: t }\nareas:\n  - { id: hq, name: HQ }\ndevices:\n  - id: d\n    area: osaka\n";
    let out = render::report(
        &check(src),
        src,
        "net.yaml",
        Lang::En,
        render::Style::default(),
    );
    assert_eq!(
        out,
        "error[R-1]: \"osaka\" is not defined in areas[].id\n \
         --> net.yaml:7:11\n  \
         |\n\
         7 |     area: osaka\n  \
         |           ^^^^^\n  \
         = /devices/0/area\n"
    );
    let ja = render::report(
        &check(src),
        src,
        "net.yaml",
        Lang::Ja,
        render::Style::default(),
    );
    assert!(ja.starts_with("error[R-1]: \"osaka\" は areas[].id に存在しません"));
}

#[test]
fn unquoted_version_gets_a_hint() {
    let report = check("drawnw: 0.3\nnetwork: { id: t }\n");
    assert_eq!(report.diagnostics.len(), 1);
    assert!(report.diagnostics[0]
        .message(Lang::En)
        .contains("without quotes"));
}

#[test]
fn old_version_says_which_version_to_write() {
    let report = check("drawnw: \"0.2.1\"\nnetwork: { id: t }\n");
    assert_eq!(report.diagnostics.len(), 1);
    let ja = report.diagnostics[0].message(Lang::Ja);
    assert!(ja.contains("\"0.3.0\""), "{ja}");
    let en = report.diagnostics[0].message(Lang::En);
    assert!(en.contains("unsupported version"), "{en}");
}

#[test]
fn anchors_say_how_to_fix() {
    let report = check("drawnw: \"0.3.0\"\nnetwork: &n { id: t }\n");
    assert_eq!(report.diagnostics.len(), 1);
    assert_eq!(report.diagnostics[0].rule, "YAML");
    let ja = report.diagnostics[0].message(Lang::Ja);
    assert!(
        ja.contains("アンカー (&) とエイリアス (*) は使えません"),
        "{ja}"
    );
}

#[test]
fn wide_characters_align_carets() {
    let src = "drawnw: \"0.3.0\"\nnetwork: { id: t }\nareas:\n  - { id: 本社, name: 本社 }\ndevices:\n  - { id: d, area: 大阪 }\n";
    let out = render::report(&check(src), src, "f", Lang::En, render::Style::default());
    // `  - { id: d, area: ` is 19 columns wide; 大阪 is 4 columns.
    assert!(
        out.contains(&format!("| {}^^^^\n", " ".repeat(19))),
        "{out}"
    );
}

#[test]
fn bom_and_crlf_are_accepted() {
    let src = "\u{feff}drawnw: \"0.3.0\"\r\nnetwork:\r\n  id: t\r\n";
    assert!(check(src).diagnostics.is_empty());
}
