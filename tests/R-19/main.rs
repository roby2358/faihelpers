//! R-19 Create node: append-child, before and after place a writable node under the right parent.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::*;

use faihelpers::node::ORDER_STEP;

#[test]
fn append_to_an_empty_parent_takes_order_step() {
    let mut store = memory_store();
    docmem(&mut store, "doc");
    let node = append(&mut store, "doc", "first");
    assert_eq!(node.parent_id.as_deref(), Some("doc"));
    assert_eq!(node.order_value, ORDER_STEP);
    assert!(!node.readonly);
    assert_eq!(store.require(&node.id).unwrap(), node);
}

#[test]
fn append_to_a_parent_with_children_goes_last() {
    let mut store = memory_store();
    docmem(&mut store, "doc");
    let first = append(&mut store, "doc", "first");
    let before_first = store.create_node(Placement::Before, &first.id, "earlier", &note_context()).unwrap();
    let last = append(&mut store, "doc", "last one");
    assert_eq!(last.order_value, first.order_value + ORDER_STEP);
    assert_eq!(child_ids(&store, "doc"), [before_first.id, first.id, last.id]);
}

#[test]
fn before_and_after_share_the_anchor_parent() {
    let mut store = memory_store();
    docmem(&mut store, "doc");
    let section = append(&mut store, "doc", "section");
    let anchor = append(&mut store, &section.id, "anchor");
    let before = store.create_node(Placement::Before, &anchor.id, "b", &note_context()).unwrap();
    let after = store.create_node(Placement::After, &anchor.id, "a", &note_context()).unwrap();
    assert_eq!(before.parent_id, Some(section.id.clone()));
    assert_eq!(after.parent_id, Some(section.id.clone()));
    assert_eq!(child_ids(&store, &section.id), [before.id, anchor.id, after.id]);
}

#[test]
fn before_or_after_a_root_is_an_error() {
    let mut store = memory_store();
    docmem(&mut store, "doc");
    for placement in [Placement::Before, Placement::After] {
        let err = store.create_node(placement, "doc", "x", &note_context()).unwrap_err();
        assert!(matches!(err, StoreError::AnchorIsRoot { .. }));
        let word = if placement == Placement::Before { "before" } else { "after" };
        assert_eq!(err.to_string(), format!("Cannot {word} sibling of root node"));
    }
    assert_eq!(store.roots().unwrap().len(), 1);
    assert!(store.children("doc").unwrap().is_empty());
}

#[test]
fn a_missing_anchor_is_an_error() {
    let mut store = memory_store();
    docmem(&mut store, "doc");
    for placement in [Placement::AppendChild, Placement::Before, Placement::After] {
        let err = store.create_node(placement, "ghost", "x", &note_context()).unwrap_err();
        assert!(matches!(err, StoreError::NotFound { .. }));
    }
    assert!(store.children("doc").unwrap().is_empty());
}
