//! Entry point for working with [drawnw](https://github.com/drawnw/spec) files.
//!
//! - [`syntax`]: reading YAML into values with source positions
//! - [`check`]: checking a file against the schema and the semantic constraints of `docs/spec.md`
//! - [`edit`]: editing a file by JSON Pointer, keeping its comments
//! - [`model`]: what the facts mean, shared by checking and drawing (IDs, IP addresses)
//! - [`layout`]: drawnw-layout files (views): their schema, how they are written, matching them
//!   with the facts. They are checked with [`check::check_layout`]
//!
//! Bindings (CLI, WebAssembly) depend on this crate rather than on the individual crates.

pub use drawnw_check as check;
pub use drawnw_edit as edit;
pub use drawnw_layout as layout;
pub use drawnw_model as model;
pub use drawnw_syntax as syntax;

/// Applies `edits` to a drawnw file or a drawnw-layout file, told apart by their content
/// (`drawnwLayout` at the top), each written in its own conventional layout.
pub fn apply_edits(src: &str, edits: &[edit::Edit]) -> Result<edit::Applied, edit::ApplyError> {
    edit::apply_edits_with(src, edits, |value| {
        if layout::is_layout(value) {
            &layout::SHAPE
        } else {
            &edit::DRAWNW
        }
    })
}
