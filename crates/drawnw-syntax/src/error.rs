//! Errors found while reading YAML.
//!
//! Messages are not rendered here; callers (such as `drawnw-check`) map each kind to their
//! own localized message.

use crate::span::Span;

/// Why a document could not be read as drawnw YAML.
#[derive(Clone, Debug, PartialEq)]
pub enum SyntaxErrorKind {
    /// The text is not well-formed YAML. `info` is the parser's description.
    Syntax { info: String },
    /// A mapping has the same key twice. `first_line` is where it first appeared.
    DuplicateKey { key: String, first_line: usize },
    /// The stream contains more than one document.
    MultipleDocuments,
    /// A mapping key is a sequence or mapping.
    NonScalarKey,
    /// A tag outside the YAML 1.2 core schema (or on the wrong kind of node).
    UnsupportedTag { tag: String },
    /// A core schema tag whose value does not match it (e.g. `!!int abc`).
    TagMismatch { tag: String, text: String },
    /// `.inf` / `.nan`, which have no JSON representation.
    NonFiniteFloat { text: String },
    /// An anchor (`&name`) or alias (`*name`) is used. drawnw files do not use them (spec ADR-0006).
    Anchor,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SyntaxError {
    pub kind: SyntaxErrorKind,
    /// JSON Pointer (RFC 6901) to the value being read when the error occurred (`""` for the root).
    pub pointer: String,
    pub span: Option<Span>,
}
