//! Editing [drawnw](https://github.com/drawnw/spec) files without losing their comments.
//!
//! [`apply_edits`] takes the text of a file and a list of [`Edit`]s, each addressed by a
//! JSON Pointer (the same form as the drawer's `DocOp`), and rewrites only the characters of
//! the values being changed. Comments, blank lines, key order and formatting elsewhere stay as
//! they are; comments inside a removed or replaced value go with it.
//!
//! New values are written in the conventional layout of the format, given as a [`Shape`]:
//! [`DRAWNW`] for a drawnw file (key order and inline arrays of the drawnw reference); other
//! formats bring their own ([`apply_edits_with`]). This crate knows no other format. After each edit the text is read back and compared with
//! the value the edit should produce; when the text is laid out in a way an edit cannot be
//! made in place, the nearest enclosing value is rewritten instead.
//!
//! The edits are applied all or nothing: if one cannot be applied, the text is left unchanged.

mod edit;
mod json;
mod render;
mod tree;

use drawnw_syntax::{load, strip_bom, SyntaxError};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use render::Layout;
pub use render::{Child, Shape, DRAWNW, NONE};

/// One change, addressed by an RFC 6901 JSON Pointer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "lowercase")]
pub enum Edit {
    /// Replace an existing array item, or add / replace an object member.
    Set { pointer: String, value: Value },
    /// Insert into an array at an index, or append with `-` (`/devices/-`).
    Insert { pointer: String, value: Value },
    /// Remove an existing array item or object member.
    Remove { pointer: String },
}

impl Edit {
    pub fn pointer(&self) -> &str {
        match self {
            Edit::Set { pointer, .. } | Edit::Insert { pointer, .. } | Edit::Remove { pointer } => {
                pointer
            }
        }
    }
}

/// The edited text and the value it now holds.
#[derive(Debug)]
pub struct Applied {
    pub src: String,
    pub value: Value,
}

/// Why an edit could not be applied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// The pointer is not a JSON Pointer (it does not start with `/`).
    BadPointer,
    /// An array index is not a number (or has leading zeros).
    BadIndex,
    /// Nothing is at the pointer (or its parent, for set and insert).
    NotFound,
    /// `insert` into something that is not an array.
    NotAnArray,
    /// `insert` or `remove` at the root.
    Root,
    /// The edited text could not be made to read back as the edited value (a bug).
    Internal,
}

#[derive(Debug, PartialEq)]
pub enum ApplyError {
    /// The text is not a document that can be edited (not YAML, or uses anchors, …).
    Syntax(Vec<SyntaxError>),
    /// Edit number `index` (0-based) could not be applied.
    Edit {
        index: usize,
        pointer: String,
        reason: Reason,
    },
}

/// Applies `edits` in order to the text of a drawnw file `src`, writing new values as [`DRAWNW`].
/// All or nothing: on error nothing is applied.
/// A file whose every line ends in CRLF is edited as if it ended in LF, and written back in CRLF.
pub fn apply_edits(src: &str, edits: &[Edit]) -> Result<Applied, ApplyError> {
    apply_edits_with(src, edits, |_| &DRAWNW)
}

/// [`apply_edits`] for any format: `shape_of` gives how new values are written, from the
/// document's value as read (to tell formats apart by their content).
pub fn apply_edits_with(
    src: &str,
    edits: &[Edit],
    shape_of: impl Fn(&Value) -> &'static Shape,
) -> Result<Applied, ApplyError> {
    let bom = if src.starts_with('\u{feff}') {
        "\u{feff}"
    } else {
        ""
    };
    let body = strip_bom(src);
    let crlf = body.contains("\r\n") && !body.replace("\r\n", "").contains('\n');
    let lf;
    let body = if crlf {
        lf = body.replace("\r\n", "\n");
        lf.as_str()
    } else {
        body
    };
    let mut value = load(body).map_err(ApplyError::Syntax)?.value;
    let layout = Layout::Map(shape_of(&value));
    let mut text: Vec<char> = body.chars().collect();
    for (index, e) in edits.iter().enumerate() {
        let fail = |reason| ApplyError::Edit {
            index,
            pointer: e.pointer().to_string(),
            reason,
        };
        let expected = json::apply(&value, e).map_err(fail)?;
        let tokens = json::tokens(e.pointer()).map_err(fail)?;
        text =
            edited(&text, layout, e, &tokens, &expected).ok_or_else(|| fail(Reason::Internal))?;
        value = expected;
    }
    let text: String = text.iter().collect();
    let text = if crlf {
        text.replace('\n', "\r\n")
    } else {
        text
    };
    Ok(Applied {
        src: format!("{bom}{text}"),
        value,
    })
}

/// The text after `e`: made in place if possible, else by rewriting the nearest enclosing
/// value that reads back right. `None` only if even rewriting the whole document fails.
fn edited(
    text: &[char],
    layout: Layout,
    e: &Edit,
    tokens: &[String],
    expected: &Value,
) -> Option<Vec<char>> {
    let root = tree::build(text)?;
    let reads_back = |t: &Vec<char>| {
        let s: String = t.iter().collect();
        load(&s).is_ok_and(|l| l.value == *expected)
    };
    if let Some(t) = edit::apply(text, &root, layout, e, tokens, expected) {
        if reads_back(&t) {
            return Some(t);
        }
    }
    #[cfg(test)]
    tests::REWRITES.with(|n| n.set(n.get() + 1));
    // The parent, then the grandparent, … then the whole document.
    (0..tokens.len())
        .rev()
        .filter_map(|depth| edit::rewrite(text, &root, layout, &tokens[..depth], expected))
        .find(reads_back)
}

#[cfg(test)]
mod tests;
