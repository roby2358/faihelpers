//! R-26 Delete subtree: the node and all its descendants go; nothing else does.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::*;

const SAMPLE: &str = "
A
  C
    F
  D
B
  E
";

#[test]
fn deleting_an_interior_node_removes_its_subtree_and_nothing_else() {
    let mut store = memory_store();
    let tree = build_tree(&mut store, "doc", SAMPLE);
    let b_before = store.nodes(&tree.id("B")).unwrap();
    store.delete_subtree(&tree.id("A")).unwrap();
    for text in ["A", "C", "F", "D"] {
        assert_eq!(store.find(&tree.id(text)).unwrap(), None, "{text} survived");
    }
    assert_eq!(store.nodes(&tree.id("B")).unwrap(), b_before);
    assert_eq!(child_ids(&store, "doc"), [tree.id("B")]);
}

#[test]
fn deleting_a_root_removes_the_docmem() {
    let mut store = memory_store();
    let tree = build_tree(&mut store, "doc", SAMPLE);
    let other = build_tree(&mut store, "other", "X\n  Y\n");
    store.delete_subtree("doc").unwrap();
    assert_eq!(store.find("doc").unwrap(), None);
    assert_eq!(store.find(&tree.id("F")).unwrap(), None);
    assert_eq!(store.roots().unwrap().into_iter().map(|n| n.id).collect::<Vec<_>>(), ["other"]);
    assert_eq!(texts(&store.nodes(&other.root).unwrap()), ["", "X", "Y"]);
}

#[test]
fn deleting_a_missing_id_is_an_error() {
    let mut store = memory_store();
    build_tree(&mut store, "doc", SAMPLE);
    assert!(matches!(store.delete_subtree("ghost"), Err(StoreError::NotFound { .. })));
    assert_eq!(store.nodes("doc").unwrap().len(), 7);
}
