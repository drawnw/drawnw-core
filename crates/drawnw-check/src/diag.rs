//! Diagnostics produced by the checker.

use serde::Serialize;

pub use drawnw_syntax::{Pos, Span};
use drawnw_syntax::{SyntaxError, SyntaxErrorKind};

use crate::i18n::{Lang, Msg};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
}

/// Rule identifiers. Semantic rules use the IDs from `docs/spec.md`;
/// `YAML` and `SCHEMA` cover the two stages that precede them.
/// `W-*` are warnings defined by this checker, not by the spec.
pub mod rule {
    pub const YAML: &str = "YAML";
    /// An edit (`applyEdits`) that could not be applied. Not a problem of the file.
    pub const EDIT: &str = "EDIT";
    pub const SCHEMA: &str = "SCHEMA";
    pub const U1: &str = "U-1";
    pub const U2: &str = "U-2";
    pub const R1: &str = "R-1";
    pub const R2: &str = "R-2";
    pub const R3: &str = "R-3";
    pub const R4: &str = "R-4";
    pub const R5: &str = "R-5";
    pub const R6: &str = "R-6";
    pub const L1: &str = "L-1";
    pub const L2: &str = "L-2";
    pub const L3: &str = "L-3";
    pub const L4: &str = "L-4";
    pub const L5: &str = "L-5";
    pub const F1: &str = "F-1";
    pub const F2: &str = "F-2";
    pub const F3: &str = "F-3";
    pub const P1: &str = "P-1";
    pub const P2: &str = "P-2";
    pub const A1: &str = "A-1";
    /// Warning: an endpoint names an interface that its device does not declare,
    /// although the device declares some interfaces (likely a typo or a naming mismatch).
    pub const W1: &str = "W-1";
    /// Warning: `ipv4` / `ipv6` of an interface or segment is not a valid CIDR of that family.
    pub const W2: &str = "W-2";
    /// Warning: an interface lists an IPv6 link-local address (reference.md: do not record it).
    pub const W3: &str = "W-3";
    /// Warning: a segment address has host bits set (it should be the network address).
    pub const W4: &str = "W-4";
    /// Warning: an interface's addresses are in several segments' networks, so it belongs to none
    /// (spec.md §7 M-3). Until 0.3.x, W-5 was an address outside the segments the interface listed.
    pub const W5: &str = "W-5";
    /// Warning: a link references a decommissioned circuit.
    pub const W6: &str = "W-6";
    /// Warning: a cable connects two interfaces of the same device.
    pub const W7: &str = "W-7";
    /// Warning: an interface address is in no segment's network (it belongs to no segment).
    pub const W8: &str = "W-8";
    /// Warning (drawnw-layout file): a second cell of the same element (layout spec P-1).
    pub const LW1: &str = drawnw_layout::matching::LW1;
    /// Warning (drawnw-layout file): a cell of an element the drawnw file does not have (layout spec P-2).
    pub const LW2: &str = drawnw_layout::matching::LW2;
}

#[derive(Clone, Debug)]
pub struct Diagnostic {
    pub rule: &'static str,
    pub severity: Severity,
    /// JSON Pointer (RFC 6901) to the offending value, e.g. `/links/2/endpoints/0`.
    pub pointer: String,
    pub span: Option<Span>,
    pub msg: Msg,
}

impl Diagnostic {
    pub fn error(rule: &'static str, pointer: impl Into<String>, msg: Msg) -> Self {
        Self {
            rule,
            severity: Severity::Error,
            pointer: pointer.into(),
            span: None,
            msg,
        }
    }

    pub fn warning(rule: &'static str, pointer: impl Into<String>, msg: Msg) -> Self {
        Self {
            severity: Severity::Warning,
            ..Self::error(rule, pointer, msg)
        }
    }

    pub fn message(&self, lang: Lang) -> String {
        self.msg.render(lang)
    }
}

impl From<SyntaxError> for Diagnostic {
    /// Reports a YAML reading error under the `YAML` rule.
    fn from(e: SyntaxError) -> Self {
        use SyntaxErrorKind as K;
        let msg = match e.kind {
            K::Syntax { info } => Msg::YamlSyntax { info },
            K::DuplicateKey { key, first_line } => Msg::YamlDuplicateKey { key, first_line },
            K::MultipleDocuments => Msg::YamlMultipleDocuments,
            K::NonScalarKey => Msg::YamlNonScalarKey,
            K::UnsupportedTag { tag } => Msg::YamlUnsupportedTag { tag },
            K::TagMismatch { tag, text } => Msg::YamlTagMismatch { tag, text },
            K::NonFiniteFloat { text } => Msg::YamlNonFiniteFloat { text },
            K::Anchor => Msg::YamlAnchor,
        };
        let mut d = Diagnostic::error(rule::YAML, e.pointer, msg);
        d.span = e.span;
        d
    }
}

/// Result of checking one document.
#[derive(Clone, Debug, Default)]
pub struct Report {
    pub diagnostics: Vec<Diagnostic>,
}

impl Report {
    pub fn is_ok(&self) -> bool {
        !self
            .diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error)
    }

    pub fn error_count(&self) -> usize {
        self.diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Error)
            .count()
    }

    pub fn warning_count(&self) -> usize {
        self.diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Warning)
            .count()
    }

    /// Language-resolved, serializable form (used by `--format json` and the wasm API).
    pub fn to_rendered(&self, lang: Lang) -> Vec<RenderedDiagnostic> {
        self.diagnostics
            .iter()
            .map(|d| RenderedDiagnostic {
                rule: d.rule,
                severity: d.severity,
                pointer: d.pointer.clone(),
                span: d.span,
                message: d.message(lang),
            })
            .collect()
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct RenderedDiagnostic {
    pub rule: &'static str,
    pub severity: Severity,
    pub pointer: String,
    pub span: Option<Span>,
    pub message: String,
}
