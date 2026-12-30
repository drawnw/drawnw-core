//! [drawnw-layout](https://github.com/drawnw/spec/tree/main/layout) files: views of a drawnw
//! file, each telling what one diagram draws (`show`) and where (`layout`).
//!
//! - [`SCHEMA_YAML`] / [`schema_json`]: the embedded schema (`layout/drawnw-layout.schema.yaml`)
//! - [`SHAPE`]: how new values are written ([`drawnw_edit::apply_edits_with`])
//! - [`matching`]: cells that do not match the facts (warnings `LW-*`)
//!
//! Depends on `drawnw-syntax`, `drawnw-model` and `drawnw-edit` only, never on the checker,
//! so that it can move to a repository of its own. Messages are the checker's (`drawnw-check`).

pub mod matching;
mod shape;

use std::sync::OnceLock;

use serde_json::Value;

pub use shape::SHAPE;

/// The drawnw-layout JSON Schema (YAML notation), from the `drawnw/spec` submodule.
pub const SCHEMA_YAML: &str = include_str!("../../../spec/layout/drawnw-layout.schema.yaml");

/// The key at the top of every drawnw-layout file, holding its version.
pub const VERSION_KEY: &str = "drawnwLayout";

/// The schema as a JSON value.
pub fn schema_json() -> &'static Value {
    static SCHEMA: OnceLock<Value> = OnceLock::new();
    SCHEMA.get_or_init(|| {
        drawnw_syntax::load(SCHEMA_YAML)
            .unwrap_or_else(|_| panic!("embedded layout schema is not valid YAML"))
            .value
    })
}

/// Whether a document is a drawnw-layout file: it says so at the top (`drawnwLayout`), whatever
/// its file name (layout/spec.md).
pub fn is_layout(value: &Value) -> bool {
    value.get(VERSION_KEY).is_some()
}
