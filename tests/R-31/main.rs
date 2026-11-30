//! R-31 Subtree nodes: the start node, then its descendants in preorder.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;

#[test]
fn nodes_from_a_root_and_from_an_interior_node() {
    let mut store = memory_store();
    let tree = build_tree(&mut store, "doc", "A\n  C\n    F\n  D\nB\n  E\n");
    assert_eq!(texts(&store.nodes("doc").unwrap()), ["", "A", "C", "F", "D", "B", "E"]);
    assert_eq!(texts(&store.nodes(&tree.id("A")).unwrap()), ["A", "C", "F", "D"]);
    assert_eq!(texts(&store.nodes(&tree.id("F")).unwrap()), ["F"]);
}
