//! R-2 Reserved id: no node has the id "last".

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::*;

#[test]
fn create_root_refuses_last_and_creates_nothing() {
    let mut store = memory_store();
    let err = store.create_root("last", &root_context()).unwrap_err();
    assert!(matches!(err, StoreError::ReservedId));
    assert!(store.find("last").unwrap().is_none());
}

#[test]
fn generated_ids_are_never_last() {
    for _ in 0..10_000 {
        assert_ne!(faihelpers::node::generate_node_id(), "last");
    }
}

#[test]
fn created_nodes_never_get_id_last() {
    let mut store = memory_store();
    docmem(&mut store, "doc");
    for _ in 0..500 {
        append(&mut store, "doc", "x");
    }
    assert!(store.find("last").unwrap().is_none());
}

/// Ported from browser/js/test_command_router.html: the refusal names the reserved reference.
#[test]
fn the_refusal_says_last_is_reserved() {
    let mut store = memory_store();
    let err = store.create_root("last", &root_context()).unwrap_err();
    assert_eq!(err.to_string(), "last is a reserved node reference and cannot be a node id");
}
