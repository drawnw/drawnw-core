//! Browser / Node.js bindings for drawnw-core.
//!
//! ```js
//! import init, { check, checkText } from "./pkg/drawnw_wasm.js";
//! await init();
//! const result = check(yamlText, "ja");   // { ok, errorCount, warningCount, diagnostics: [...] }
//! const parsed = parse(yamlText, "ja");   // { ok, value, hasComments, diagnostics: [...] }
//! const edited = applyEdits(yamlText, [{ op: "set", pointer: "/network/name", value: "本社" }], "ja");
//! // { ok, src, value, diagnostics: [...] }
//! const lines = taps(parsed.value);          // [{ interface, segment, addresses }]
//! const view = checkLayout(viewText, yamlText, "ja"); // like check, for a drawnw-layout file
//! console.log(checkText(yamlText, "net.yaml", "en"));
//! ```

use drawnw::check::{render, rule, Diagnostic, Lang, Msg, RenderedDiagnostic, Report};
use drawnw::edit::{ApplyError, Edit, Reason};
use serde::Serialize;
use wasm_bindgen::prelude::*;

#[wasm_bindgen(typescript_custom_section)]
const TS_TYPES: &str = r#"
export interface Pos { line: number; column: number }
export interface Span { start: Pos; end: Pos }
export interface Diagnostic {
  /** "YAML" | "SCHEMA" | spec.md rule ID such as "R-1" | checker warning such as "W-1" (drawnw-layout files: "LW-1") */
  rule: string;
  severity: "error" | "warning";
  /** JSON Pointer to the offending value */
  pointer: string;
  span: Span | null;
  message: string;
}
export interface CheckResult { ok: boolean; errorCount: number; warningCount: number; diagnostics: Diagnostic[] }
export interface ParseResult {
  /** true if the text is a well-formed YAML document (the schema is not checked) */
  ok: boolean;
  /** The document as plain JSON values (YAML 1.2 core schema); null when ok is false */
  value: unknown;
  /** Whether the text contains at least one comment; false when ok is false */
  hasComments: boolean;
  /** YAML errors (rule "YAML"); empty when ok is true */
  diagnostics: Diagnostic[];
}
/** One change, addressed by a JSON Pointer (RFC 6901). */
export type Edit =
  | { op: "set"; pointer: string; value: unknown }
  | { op: "insert"; pointer: string; value: unknown }
  | { op: "remove"; pointer: string };
/** Which segment an interface with an address belongs to (drawnw spec.md §7). */
export interface Membership {
  /** JSON Pointer to the interface, such as "/devices/0/interfaces/1" */
  interface: string;
  /** The segment it belongs to: the one candidate. Absent with no candidate or several */
  segment?: string;
  /** The segments whose network holds one of its addresses (ipv4's, then ipv6's) */
  candidates: string[];
}
/** An interface that belongs to a segment, with its addresses there: a line of kind bus (B-4). */
export interface Tap {
  /** JSON Pointer to the interface, such as "/devices/0/interfaces/1" */
  interface: string;
  /** The segment's ID */
  segment: string;
  /** Host parts (".1", "::1"; H-1〜H-3) of the addresses in the network: ipv4, then ipv6. Never empty */
  addresses: string[];
}
export interface ApplyEditsResult {
  /** true if every edit was applied; when false, nothing was */
  ok: boolean;
  /** The edited text; the text given, unchanged, when ok is false */
  src: string;
  /** The edited document as plain JSON values; null when ok is false */
  value: unknown;
  /** Why the edits could not be applied (rule "YAML" or "EDIT"); empty when ok is true */
  diagnostics: Diagnostic[];
}
"#;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CheckResult {
    ok: bool,
    error_count: usize,
    warning_count: usize,
    diagnostics: Vec<RenderedDiagnostic>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ParseResult {
    ok: bool,
    value: serde_json::Value,
    has_comments: bool,
    diagnostics: Vec<RenderedDiagnostic>,
}

fn lang_of(lang: Option<String>) -> Lang {
    lang.as_deref().map_or(Lang::En, Lang::from_tag)
}

fn to_js<T: Serialize>(value: &T) -> Result<JsValue, JsError> {
    value
        .serialize(&serde_wasm_bindgen::Serializer::json_compatible())
        .map_err(|e| JsError::new(&e.to_string()))
}

/// Checks a drawnw document. `lang` is a language tag ("ja", "en", "ja-JP", …; default "en").
#[wasm_bindgen(unchecked_return_type = "CheckResult")]
pub fn check(src: &str, lang: Option<String>) -> Result<JsValue, JsError> {
    let report = drawnw::check::check(src);
    to_js(&CheckResult {
        ok: report.is_ok(),
        error_count: report.error_count(),
        warning_count: report.warning_count(),
        diagnostics: report.to_rendered(lang_of(lang)),
    })
}

/// Reads a drawnw document without checking it against the schema.
/// Use it to load a file into an editor; use `check` to find problems.
#[wasm_bindgen(unchecked_return_type = "ParseResult")]
pub fn parse(src: &str, lang: Option<String>) -> Result<JsValue, JsError> {
    let result = match drawnw::syntax::parse(src) {
        Ok(p) => ParseResult {
            ok: true,
            value: p.value,
            has_comments: p.has_comments,
            diagnostics: Vec::new(),
        },
        Err(errors) => ParseResult {
            ok: false,
            value: serde_json::Value::Null,
            has_comments: false,
            diagnostics: drawnw::check::syntax_report(errors).to_rendered(lang_of(lang)),
        },
    };
    to_js(&result)
}

#[derive(Serialize)]
struct ApplyEditsResult {
    ok: bool,
    src: String,
    value: serde_json::Value,
    diagnostics: Vec<RenderedDiagnostic>,
}

/// Applies `edits` to a drawnw document or a drawnw-layout file (told apart by content),
/// changing only the edited values: comments and formatting elsewhere are kept.
/// All or nothing: if one edit cannot be applied, none is.
#[wasm_bindgen(js_name = applyEdits, unchecked_return_type = "ApplyEditsResult")]
pub fn apply_edits(
    src: &str,
    #[wasm_bindgen(unchecked_param_type = "Edit[]")] edits: JsValue,
    lang: Option<String>,
) -> Result<JsValue, JsError> {
    let edits: Vec<Edit> =
        serde_wasm_bindgen::from_value(edits).map_err(|e| JsError::new(&format!("edits: {e}")))?;
    let lang = lang_of(lang);
    let result = match drawnw::apply_edits(src, &edits) {
        Ok(applied) => ApplyEditsResult {
            ok: true,
            src: applied.src,
            value: applied.value,
            diagnostics: Vec::new(),
        },
        Err(err) => ApplyEditsResult {
            ok: false,
            src: src.to_string(),
            value: serde_json::Value::Null,
            diagnostics: match err {
                ApplyError::Syntax(errors) => {
                    drawnw::check::syntax_report(errors).to_rendered(lang)
                }
                ApplyError::Edit {
                    index,
                    pointer,
                    reason,
                } => {
                    let n = index + 1;
                    let msg = match reason {
                        Reason::BadPointer => Msg::EditBadPointer { n },
                        Reason::BadIndex => Msg::EditBadIndex { n },
                        Reason::NotFound => Msg::EditNotFound { n },
                        Reason::NotAnArray => Msg::EditNotAnArray { n },
                        Reason::Root => Msg::EditRoot { n },
                        Reason::Internal => Msg::EditInternal { n },
                    };
                    Report {
                        diagnostics: vec![Diagnostic::error(rule::EDIT, pointer, msg)],
                    }
                    .to_rendered(lang)
                }
            },
        },
    };
    to_js(&result)
}

/// Checks a drawnw-layout file (a view): its schema, and given `facts` (the text of the drawnw
/// file it views), its cells against the facts (warnings LW-1, LW-2).
#[wasm_bindgen(js_name = checkLayout, unchecked_return_type = "CheckResult")]
pub fn check_layout(
    src: &str,
    facts: Option<String>,
    lang: Option<String>,
) -> Result<JsValue, JsError> {
    let report = drawnw::check::check_layout(src, facts.as_deref());
    to_js(&CheckResult {
        ok: report.is_ok(),
        error_count: report.error_count(),
        warning_count: report.warning_count(),
        diagnostics: report.to_rendered(lang_of(lang)),
    })
}

/// Every interface that belongs to a segment (drawnw spec.md §7), with its addresses there: the
/// lines of kind bus. `facts` is a drawnw document as plain values (from `parse`), a draft too.
/// Addresses are read as `check` reads them (W-2, W-5, W-8).
#[wasm_bindgen(unchecked_return_type = "Tap[]")]
pub fn taps(
    #[wasm_bindgen(unchecked_param_type = "unknown")] facts: JsValue,
) -> Result<JsValue, JsError> {
    let facts: serde_json::Value = serde_wasm_bindgen::from_value(facts).unwrap_or_default();
    to_js(&drawnw::model::facts::taps(&facts))
}

/// Which segment each interface with an address belongs to (drawnw spec.md §7): the one segment
/// whose network holds its addresses, none when there is none or several. A draft too.
#[wasm_bindgen(unchecked_return_type = "Membership[]")]
pub fn memberships(
    #[wasm_bindgen(unchecked_param_type = "unknown")] facts: JsValue,
) -> Result<JsValue, JsError> {
    let facts: serde_json::Value = serde_wasm_bindgen::from_value(facts).unwrap_or_default();
    to_js(&drawnw::model::facts::memberships(&facts))
}

/// The host part (".1", "::1") of an interface address in a segment's network, or `undefined`
/// when it is not in the network (or either cannot be read). `family` is "ipv4" or "ipv6".
#[wasm_bindgen(js_name = hostPart)]
pub fn host_part(
    address: &str,
    network: &str,
    #[wasm_bindgen(unchecked_param_type = "\"ipv4\" | \"ipv6\"")] family: &str,
) -> Option<String> {
    drawnw::model::address::host(address, network, family == "ipv6")
}

/// Same as `check`, but returns the human-readable text produced by the CLI (no colors).
#[wasm_bindgen(js_name = checkText)]
pub fn check_text(src: &str, file_name: Option<String>, lang: Option<String>) -> String {
    let report = drawnw::check::check(src);
    render::report(
        &report,
        src,
        file_name.as_deref().unwrap_or("<input>"),
        lang_of(lang),
        render::Style::default(),
    )
}

/// The embedded drawnw JSON Schema as a plain object.
#[wasm_bindgen]
pub fn schema() -> Result<JsValue, JsError> {
    to_js(drawnw::check::schema_json())
}

/// The embedded drawnw-layout JSON Schema as a plain object.
#[wasm_bindgen(js_name = layoutSchema)]
pub fn layout_schema() -> Result<JsValue, JsError> {
    to_js(drawnw::layout::schema_json())
}

/// Version of this checker.
#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}
