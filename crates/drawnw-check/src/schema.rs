//! JSON Schema validation against the embedded schemas: `drawnw.schema.yaml` for drawnw files,
//! `drawnw-layout.schema.yaml` (from `drawnw-layout`) for drawnw-layout files.

use std::sync::OnceLock;

use drawnw_syntax::{escape, SpanMap};
use jsonschema::error::{TypeKind, ValidationErrorKind};
use jsonschema::Validator;
use serde_json::Value;

use crate::diag::{rule, Diagnostic};
use crate::i18n::Msg;

/// The drawnw JSON Schema (YAML notation), from the `drawnw/spec` submodule.
pub const SCHEMA_YAML: &str = include_str!("../../../spec/drawnw/drawnw.schema.yaml");

/// The schema as a JSON value.
pub fn schema_json() -> &'static Value {
    static SCHEMA: OnceLock<Value> = OnceLock::new();
    SCHEMA.get_or_init(|| {
        drawnw_syntax::load(SCHEMA_YAML)
            .unwrap_or_else(|_| panic!("embedded schema is not valid YAML"))
            .value
    })
}

/// A schema, compiled, with what its messages need.
pub(crate) struct Schema {
    validator: Validator,
    /// The key holding the version (`drawnw`, `drawnwLayout`).
    version_key: &'static str,
    /// The version line the schema accepts (`"0.3"`), from the pattern of the version
    /// (`^0\.3\.(0|[1-9][0-9]*)$`: every `0.3.x`, README of the spec).
    line: String,
    /// Pointers to a value whose `oneOf` failed, and the message saying what it should be.
    one_of: fn(&str) -> Option<Msg>,
}

impl Schema {
    fn new(json: &Value, version_key: &'static str, one_of: fn(&str) -> Option<Msg>) -> Schema {
        let pattern = json["properties"][version_key]["pattern"]
            .as_str()
            .expect("the schema gives the version as a pattern");
        let line = pattern
            .strip_prefix('^')
            .and_then(|p| p.split_once("\\.(").map(|(line, _)| line))
            .expect("the version pattern is ^XX\\.YY\\.(…)$")
            .replace("\\.", ".");
        Schema {
            validator: jsonschema::validator_for(json).expect("embedded schema must compile"),
            version_key,
            line,
            one_of,
        }
    }
}

/// The drawnw file's schema.
pub(crate) fn drawnw() -> &'static Schema {
    static SCHEMA: OnceLock<Schema> = OnceLock::new();
    SCHEMA.get_or_init(|| {
        Schema::new(schema_json(), "drawnw", |ptr| {
            let parts: Vec<&str> = ptr.split('/').collect();
            matches!(parts.as_slice(), ["", "links", _, "endpoints", _]).then_some(Msg::BadEndpoint)
        })
    })
}

/// The drawnw-layout file's schema.
pub(crate) fn layout() -> &'static Schema {
    static SCHEMA: OnceLock<Schema> = OnceLock::new();
    SCHEMA.get_or_init(|| {
        Schema::new(
            drawnw_layout::schema_json(),
            drawnw_layout::VERSION_KEY,
            |ptr| {
                let parts: Vec<&str> = ptr.split('/').collect();
                matches!(parts.as_slice(), ["", "layout", _]).then_some(Msg::BadCell)
            },
        )
    })
}

fn json_type_of(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(n) if n.is_i64() || n.is_u64() => "integer",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

/// Validates `value` against `schema` and appends one diagnostic per violation.
pub(crate) fn validate(schema: &Schema, value: &Value, spans: &SpanMap, out: &mut Vec<Diagnostic>) {
    let version = format!("/{}", schema.version_key);
    for err in schema.validator.iter_errors(value) {
        let ptr = err.instance_path().as_str().to_string();
        let mut push = |ptr: String, msg: Msg, on_key: bool| {
            let mut d = Diagnostic::error(rule::SCHEMA, ptr, msg);
            d.span = if on_key {
                spans.key(&d.pointer)
            } else {
                spans.value(&d.pointer)
            };
            out.push(d);
        };
        match err.kind() {
            ValidationErrorKind::AdditionalProperties { unexpected } => {
                for field in unexpected {
                    let child = format!("{ptr}/{}", escape(field));
                    push(
                        child,
                        Msg::UnknownField {
                            field: field.clone(),
                        },
                        true,
                    );
                }
            }
            ValidationErrorKind::Required { property } => {
                let field = property
                    .as_str()
                    .map_or_else(|| property.to_string(), str::to_string);
                push(ptr, Msg::MissingField { field }, false);
            }
            ValidationErrorKind::Type { kind } => {
                let expected = match kind {
                    TypeKind::Single(t) => vec![t.to_string()],
                    TypeKind::Multiple(set) => set.iter().map(|t| t.to_string()).collect(),
                };
                let actual = value.pointer(&ptr).map_or("null", json_type_of);
                let msg = if ptr == version && matches!(actual, "integer" | "number") {
                    // `drawnw: 0.3` without quotes is read as a number.
                    Msg::VersionNotString {
                        expected: format!("\"{}.0\"", schema.line),
                    }
                } else {
                    Msg::WrongType { expected, actual }
                };
                push(ptr, msg, false);
            }
            ValidationErrorKind::Enum { options } => {
                let options = match options.as_ref() {
                    Value::Array(a) => a
                        .iter()
                        .map(|o| o.as_str().map_or_else(|| o.to_string(), str::to_string))
                        .collect(),
                    other => vec![other.to_string()],
                };
                push(ptr, Msg::NotInEnum { options }, false);
            }
            ValidationErrorKind::Constant { expected_value } => push(
                ptr,
                Msg::NotConst {
                    expected: expected_value.to_string(),
                },
                false,
            ),
            ValidationErrorKind::Pattern { .. } if ptr == version => push(
                ptr,
                Msg::UnsupportedVersion {
                    line: schema.line.clone(),
                },
                false,
            ),
            ValidationErrorKind::MinItems { limit } => {
                push(ptr, Msg::TooFewItems { limit: *limit }, false)
            }
            ValidationErrorKind::MaxItems { limit } => {
                push(ptr, Msg::TooManyItems { limit: *limit }, false)
            }
            ValidationErrorKind::UniqueItems => push(ptr, Msg::DuplicateItems, false),
            ValidationErrorKind::Minimum { limit } => push(
                ptr,
                Msg::BelowMinimum {
                    limit: limit.to_string(),
                },
                false,
            ),
            ValidationErrorKind::Maximum { limit } => push(
                ptr,
                Msg::AboveMaximum {
                    limit: limit.to_string(),
                },
                false,
            ),
            ValidationErrorKind::OneOfNotValid { .. }
            | ValidationErrorKind::OneOfMultipleValid { .. }
                if (schema.one_of)(&ptr).is_some() =>
            {
                let msg = (schema.one_of)(&ptr).unwrap_or(Msg::BadEndpoint);
                push(ptr, msg, false)
            }
            _ => push(
                ptr,
                Msg::SchemaOther {
                    detail: err.to_string(),
                },
                false,
            ),
        }
    }
}
