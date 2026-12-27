//! Edits applied to JSON values: the meaning of an edit, which the text must end up matching.

use serde_json::Value;

use crate::{Edit, Reason};

/// Splits an RFC 6901 JSON Pointer into unescaped tokens (`""` is the root: no tokens).
pub(crate) fn tokens(pointer: &str) -> Result<Vec<String>, Reason> {
    if pointer.is_empty() {
        return Ok(Vec::new());
    }
    let rest = pointer.strip_prefix('/').ok_or(Reason::BadPointer)?;
    Ok(rest
        .split('/')
        .map(|t| t.replace("~1", "/").replace("~0", "~"))
        .collect())
}

/// An array index token. `-` (one past the end) only when `allow_end`.
pub(crate) fn index(token: &str, len: usize, allow_end: bool) -> Result<usize, Reason> {
    if allow_end && token == "-" {
        return Ok(len);
    }
    let valid =
        token == "0" || (!token.starts_with('0') && token.bytes().all(|b| b.is_ascii_digit()));
    if token.is_empty() || !valid {
        return Err(Reason::BadIndex);
    }
    let i: usize = token.parse().map_err(|_| Reason::BadIndex)?;
    if i > len || (!allow_end && i == len) {
        return Err(Reason::NotFound);
    }
    Ok(i)
}

/// The value `edit` produces from `doc`.
///
/// - set: replace an existing array item, or add / replace an object member (the root too)
/// - insert: insert into an array at an index, or append with `-`
/// - remove: remove an existing array item or object member
pub(crate) fn apply(doc: &Value, edit: &Edit) -> Result<Value, Reason> {
    let tokens = tokens(edit.pointer())?;
    let mut out = doc.clone();
    let Some((last, parents)) = tokens.split_last() else {
        return match edit {
            Edit::Set { value, .. } => Ok(value.clone()),
            _ => Err(Reason::Root),
        };
    };
    let mut node = &mut out;
    for t in parents {
        node = match node {
            Value::Array(a) => {
                let i = index(t, a.len(), false)?;
                &mut a[i]
            }
            Value::Object(m) => m.get_mut(t).ok_or(Reason::NotFound)?,
            _ => return Err(Reason::NotFound),
        };
    }
    match (node, edit) {
        (Value::Array(a), Edit::Set { value, .. }) => {
            let i = index(last, a.len(), false)?;
            a[i] = value.clone();
        }
        (Value::Array(a), Edit::Insert { value, .. }) => {
            let i = index(last, a.len(), true)?;
            a.insert(i, value.clone());
        }
        (Value::Array(a), Edit::Remove { .. }) => {
            let i = index(last, a.len(), false)?;
            a.remove(i);
        }
        (Value::Object(m), Edit::Set { value, .. }) => {
            m.insert(last.clone(), value.clone());
        }
        (Value::Object(_), Edit::Insert { .. }) => return Err(Reason::NotAnArray),
        (Value::Object(m), Edit::Remove { .. }) => {
            m.remove(last).ok_or(Reason::NotFound)?;
        }
        _ => return Err(Reason::NotFound),
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn set(p: &str, v: Value) -> Edit {
        Edit::Set {
            pointer: p.into(),
            value: v,
        }
    }

    #[test]
    fn pointers_are_unescaped() {
        assert_eq!(tokens("/a~1b/c~0d").unwrap(), ["a/b", "c~d"]);
        assert_eq!(tokens("").unwrap(), Vec::<String>::new());
        assert_eq!(tokens("a"), Err(Reason::BadPointer));
    }

    #[test]
    fn edits_follow_the_drawer() {
        let doc = json!({"devices": [{"id": "a"}, {"id": "b"}]});
        assert_eq!(
            apply(&doc, &set("/devices/1/area", json!("hq"))).unwrap(),
            json!({"devices": [{"id": "a"}, {"id": "b", "area": "hq"}]})
        );
        let ins = Edit::Insert {
            pointer: "/devices/-".into(),
            value: json!({"id": "c"}),
        };
        assert_eq!(apply(&doc, &ins).unwrap()["devices"][2], json!({"id": "c"}));
        let rm = Edit::Remove {
            pointer: "/devices/0".into(),
        };
        assert_eq!(apply(&doc, &rm).unwrap(), json!({"devices": [{"id": "b"}]}));
    }

    #[test]
    fn missing_paths_are_errors() {
        let doc = json!({"devices": [{"id": "a"}]});
        assert_eq!(
            apply(&doc, &set("/devices/5/area", json!("x"))),
            Err(Reason::NotFound)
        );
        assert_eq!(
            apply(&doc, &set("/devices/1", json!({}))),
            Err(Reason::NotFound)
        );
        assert_eq!(
            apply(&doc, &set("/devices/01", json!({}))),
            Err(Reason::BadIndex)
        );
        let rm = Edit::Remove {
            pointer: "/nope".into(),
        };
        assert_eq!(apply(&doc, &rm), Err(Reason::NotFound));
        let ins = Edit::Insert {
            pointer: "/devices/0/id".into(),
            value: json!(1),
        };
        assert_eq!(apply(&doc, &ins), Err(Reason::NotAnArray));
        let ins = Edit::Insert {
            pointer: "/x".into(),
            value: json!(1),
        };
        assert_eq!(apply(&doc, &ins), Err(Reason::NotAnArray));
    }
}
