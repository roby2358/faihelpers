//! R-36 Root of node: follow parent links to the root; a broken or circular chain is an error.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::*;

#[test]
fn a_deep_node_reaches_its_root() {
    let mut store = memory_store();
    let tree = build_tree(&mut store, "doc", "a\n  b\n    c\n      d\n");
    assert_eq!(store.root_of(&tree.id("d")).unwrap().id, "doc");
    assert_eq!(store.root_of("doc").unwrap().id, "doc");
}

#[test]
fn a_missing_parent_row_is_an_error() {
    let (store, raw, _) = file_store("r36_missing");
    // With enforcement off on the raw connection, it can write an orphan.
    raw.pragma_update(None, "foreign_keys", "OFF").unwrap();
    raw.execute(
        "INSERT INTO nodes VALUES ('orphan', 'gone', 'x', 1.0, 1, 't', 't', 'note', '', '', 0, 'h')",
        [],
    )
    .unwrap();
    assert!(matches!(store.root_of("orphan"), Err(StoreError::NotFound { id }) if id == "gone"));
}

#[test]
fn a_parent_cycle_is_an_error() {
    let (mut store, raw, _) = file_store("r36_cycle");
    let tree = build_tree(&mut store, "doc", "a\n  b\n");
    raw.execute("UPDATE nodes SET parent_id = ?1 WHERE id = ?2", [tree.id("b"), tree.id("a")]).unwrap();
    assert!(matches!(store.root_of(&tree.id("b")), Err(StoreError::Cycle { .. })));
}

#[test]
fn a_missing_node_is_an_error() {
    let store = memory_store();
    assert!(matches!(store.root_of("ghost"), Err(StoreError::NotFound { .. })));
}
