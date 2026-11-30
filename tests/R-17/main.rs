//! R-17 Metadata line: id, context string and updated_at separated by single spaces.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;

use faihelpers::node::metadata_line;

#[test]
fn empty_name_and_value_leave_two_colons() {
    let mut store = memory_store();
    docmem(&mut store, "doc");
    let node = append(&mut store, "doc", "x");
    assert_eq!(metadata_line(&node), format!("{} note:: {}", node.id, node.updated_at));
}

#[test]
fn full_context_is_joined_by_colons() {
    let mut store = memory_store();
    let root = docmem(&mut store, "doc");
    assert_eq!(metadata_line(&root), format!("doc root:purpose:document {}", root.updated_at));
}
