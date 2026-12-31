use std::path::PathBuf;
use std::process::Command;

fn fixture(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../drawnw-check/tests/fixtures")
        .join(rel)
}

fn run(args: &[&std::ffi::OsStr]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_drawnw-check"))
        .args(args)
        .env_remove("NO_COLOR")
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

#[test]
fn exit_code_0_for_valid_files() {
    let f = fixture("valid/minimal.yaml");
    let (code, stdout, stderr) = run(&["--lang".as_ref(), "en".as_ref(), f.as_os_str()]);
    assert_eq!(code, 0);
    assert!(stdout.is_empty());
    assert!(stderr.contains("no problems found"));
}

#[test]
fn warnings_are_shown_but_exit_code_stays_0() {
    let f = fixture("warning/W-1_undeclared_interface.yaml");
    let (code, stdout, stderr) = run(&["--lang".as_ref(), "en".as_ref(), f.as_os_str()]);
    assert_eq!(code, 0);
    assert!(stdout.contains("warning[W-1]"));
    assert!(stderr.contains("0 error(s), 1 warning(s)"));
}

#[test]
fn exit_code_1_for_violations_and_no_color_when_piped() {
    let f = fixture("invalid/R-1_unknown_area.yaml");
    let (code, stdout, _) = run(&["--lang".as_ref(), "ja".as_ref(), f.as_os_str()]);
    assert_eq!(code, 1);
    assert!(stdout.contains("error[R-1]: \"osaka\" は areas[].id に存在しません"));
    assert!(!stdout.contains('\x1b'));
}

#[test]
fn exit_code_2_for_missing_file_and_json_output() {
    let f = fixture("invalid/P-2_circuit_reused.yaml");
    let (code, stdout, _) = run(&[
        "--format".as_ref(),
        "json".as_ref(),
        f.as_os_str(),
        "does-not-exist.yaml".as_ref(),
    ]);
    assert_eq!(code, 2);
    let v: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(v["error_count"], 1);
    assert_eq!(v["files"][0]["diagnostics"][0]["rule"], "P-2");
    assert!(v["files"][1]["io_error"].is_string());
}

#[test]
fn summary_counts_only_files_that_could_be_read() {
    let f = fixture("valid/minimal.yaml");
    let (code, _, stderr) = run(&[
        "--lang".as_ref(),
        "en".as_ref(),
        f.as_os_str(),
        "does-not-exist.yaml".as_ref(),
    ]);
    assert_eq!(code, 2);
    assert!(stderr.contains("checked 1 file(s)"), "{stderr}");
}

#[test]
fn stdin_can_be_given_only_once() {
    let (code, stdout, stderr) = run(&["-".as_ref(), "-".as_ref()]);
    assert_eq!(code, 2);
    assert!(stdout.is_empty());
    assert!(stderr.contains("only once"), "{stderr}");
}

#[test]
fn print_schema_cannot_be_combined_with_files() {
    let f = fixture("invalid/R-1_unknown_area.yaml");
    let (code, stdout, _) = run(&["--print-schema".as_ref(), f.as_os_str()]);
    assert_eq!(code, 2);
    assert!(stdout.is_empty());
}

/// A folder with a view of the drawnw reference example, written as `network.drawnw.yaml`.
fn view_folder(name: &str, view: &str, with_facts: bool) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("drawnw-cli-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    if with_facts {
        std::fs::copy(
            fixture("valid/reference_example.yaml"),
            dir.join("network.drawnw.yaml"),
        )
        .unwrap();
    }
    std::fs::write(dir.join("v.drawnw-layout.yaml"), view).unwrap();
    dir.join("v.drawnw-layout.yaml")
}

const VIEW: &str = "drawnwLayout: \"0.4.0\"\nsource: network.drawnw.yaml\nkind: diagram\ntitle: T\nlayout:\n  - { device: hq-rt01, row: 0, column: 0 }\n  - { device: hq-rt99, row: 0, column: 1 }\n";

#[test]
fn views_are_matched_with_their_source() {
    let f = view_folder("matched", VIEW, true);
    let (code, stdout, stderr) = run(&["--lang".as_ref(), "en".as_ref(), f.as_os_str()]);
    assert_eq!(code, 0, "{stdout}{stderr}");
    assert!(
        stdout.contains("warning[LW-2]: device: hq-rt99 is not in the drawnw file"),
        "{stdout}"
    );
    assert!(stderr.contains("0 error(s), 1 warning(s)"), "{stderr}");
}

#[test]
fn views_without_their_source_are_checked_alone() {
    let f = view_folder("alone", &VIEW.replace("title: T\n", ""), false);
    let (code, stdout, stderr) = run(&["--lang".as_ref(), "en".as_ref(), f.as_os_str()]);
    assert_eq!(code, 1);
    assert!(stdout.contains("error[SCHEMA]"), "{stdout}");
    assert!(!stdout.contains("LW-2"), "{stdout}");
    assert!(
        stderr.contains("the cells are not matched with the drawnw file"),
        "{stderr}"
    );
}

#[test]
fn prints_the_layout_schema() {
    let (code, stdout, _) = run(&["--print-layout-schema".as_ref()]);
    assert_eq!(code, 0);
    let v: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(v["title"], "drawnw-layout");
}
