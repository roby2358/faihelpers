//! R-18 Create root: refuses "", "last" and a taken id; a new root has empty text and order 0.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::*;

#[test]
fn a_new_id_creates_an_empty_root() {
    let mut store = memory_store();
    let root = store.create_root("doc", &root_context()).unwrap();
    let stored = store.require("doc").unwrap();
    assert_eq!(stored, root);
    assert_eq!(stored.parent_id, None);
    assert_eq!(stored.text, "");
    assert_eq!(stored.order_value, 0.0);
    assert_eq!(stored.token_count, 0);
    assert!(!stored.readonly);
    assert_eq!(stored.context(), root_context());
    assert_eq!(stored.created_at, stored.updated_at);
}

#[test]
fn the_same_id_again_is_refused() {
    let mut store = memory_store();
    docmem(&mut store, "doc");
    let before = store.require("doc").unwrap();
    let err = store.create_root("doc", &Context::new("other", "", "")).unwrap_err();
    assert!(matches!(err, StoreError::IdTaken { .. }));
    assert_eq!(store.require("doc").unwrap(), before);
}

#[test]
fn an_interior_id_is_refused_too() {
    let mut store = memory_store();
    docmem(&mut store, "doc");
    let child = append(&mut store, "doc", "x");
    assert!(matches!(store.create_root(&child.id, &root_context()), Err(StoreError::IdTaken { .. })));
}

#[test]
fn an_empty_id_is_refused() {
    let mut store = memory_store();
    assert!(matches!(store.create_root("", &root_context()), Err(StoreError::EmptyId)));
    assert!(store.roots().unwrap().is_empty());
}

#[test]
fn the_reserved_id_is_refused() {
    let mut store = memory_store();
    assert!(matches!(store.create_root("last", &root_context()), Err(StoreError::ReservedId)));
    assert!(store.roots().unwrap().is_empty());
}
