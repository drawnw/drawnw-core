//! What the facts of a [drawnw](https://github.com/drawnw/spec) file mean, shared by checking
//! (`drawnw-check`) and drawing (`drawnw-layout`, the drawer), so that both read them the same way.
//!
//! - [`cidr`]: IP addresses and networks as the address warnings (W-2〜W-5, W-8) read them
//! - [`address`]: whether an interface's address is in a segment, and its host part (kind bus)
//! - [`facts`]: reading the facts loosely, from a draft that may not match the schema; which
//!   segment each interface belongs to, from its addresses (spec.md §7)

pub mod address;
pub mod cidr;
pub mod facts;
