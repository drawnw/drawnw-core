//! Validator for [drawnw](https://github.com/drawnw/spec) files, and for drawnw-layout files
//! (views of a drawnw file: [`check_layout`]).
//!
//! Pipeline: YAML (with positions) → JSON Schema → typed model → semantic rules (`docs/spec.md`).
//! Addresses are read with `drawnw-model`, as drawing reads them.
//! The crate performs no I/O, so the same code runs natively, on WASI and in the browser.

pub mod diag;
pub mod i18n;
mod model;
pub mod render;
mod rules;
mod schema;

pub use diag::{rule, Diagnostic, Pos, RenderedDiagnostic, Report, Severity, Span};
pub use drawnw_syntax::{strip_bom, SyntaxError};
pub use i18n::{Lang, Msg};
pub use schema::{schema_json, SCHEMA_YAML};

/// Checks one drawnw document.
pub fn check(src: &str) -> Report {
    let src = strip_bom(src);
    let loaded = match drawnw_syntax::load(src) {
        Ok(l) => l,
        Err(errors) => return syntax_report(errors),
    };

    let mut diagnostics = Vec::new();
    schema::validate(
        schema::drawnw(),
        &loaded.value,
        &loaded.spans,
        &mut diagnostics,
    );
    if !diagnostics.is_empty() {
        // Semantic rules assume a schema-valid document.
        return finish(diagnostics);
    }

    match serde_json::from_value::<model::Doc>(loaded.value.clone()) {
        Ok(doc) => finish(rules::check(&doc, &loaded.value, &loaded.spans)),
        Err(e) => finish(vec![Diagnostic::error(
            rule::SCHEMA,
            "",
            Msg::SchemaOther {
                detail: format!(
                    "internal error: schema-valid document did not map to the model: {e}"
                ),
            },
        )]),
    }
}

/// Checks one drawnw-layout file: its schema (`layout/drawnw-layout.schema.yaml`), and, given
/// the text of the drawnw file it views (`facts`), its cells against the facts (`LW-*`
/// warnings). The facts are read loosely: a draft that does not match the schema works too;
/// facts that cannot be read as YAML are not matched.
pub fn check_layout(src: &str, facts: Option<&str>) -> Report {
    let src = strip_bom(src);
    let loaded = match drawnw_syntax::load(src) {
        Ok(l) => l,
        Err(errors) => return syntax_report(errors),
    };
    let mut diagnostics = Vec::new();
    schema::validate(
        schema::layout(),
        &loaded.value,
        &loaded.spans,
        &mut diagnostics,
    );
    let facts = facts.and_then(|f| drawnw_syntax::load(strip_bom(f)).ok());
    if let Some(facts) = facts {
        use drawnw_layout::matching::{self, Finding};
        for f in matching::check(&loaded.value, &facts.value) {
            let msg = match &f {
                Finding::Duplicate { element, first, .. } => Msg::CellDuplicate {
                    element: element.to_string(),
                    first: *first,
                },
                Finding::Unknown { element, .. } => Msg::CellUnknown {
                    element: element.to_string(),
                },
            };
            let mut d = Diagnostic::warning(f.rule(), f.pointer(), msg);
            d.span = loaded.spans.value(&d.pointer);
            diagnostics.push(d);
        }
    }
    finish(diagnostics)
}

/// Reports YAML reading errors (from [`drawnw_syntax::parse`] or `load`) the same way [`check`] does.
pub fn syntax_report(errors: Vec<SyntaxError>) -> Report {
    finish(errors.into_iter().map(Diagnostic::from).collect())
}

fn finish(mut diagnostics: Vec<Diagnostic>) -> Report {
    // Stable order: by position, then rule.
    diagnostics.sort_by(|a, b| {
        let pa = a.span.map(|s| s.start);
        let pb = b.span.map(|s| s.start);
        pa.cmp(&pb).then_with(|| a.rule.cmp(b.rule))
    });
    Report { diagnostics }
}
