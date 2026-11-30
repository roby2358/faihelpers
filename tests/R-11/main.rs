//! R-11 Explicit creation: a root id that was never created is an error and creates nothing.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::*;

#[test]
fn reading_a_missing_root_is_an_error() {
    let (store, raw, _) = file_store("r11_read");
    assert!(matches!(store.require("ghost"), Err(StoreError::NotFound { .. })));
    assert!(matches!(store.children("ghost"), Err(StoreError::NotFound { .. })));
    assert_eq!(node_count(&raw), 0);
}

#[test]
fn walking_a_missing_root_is_an_error() {
    let (store, raw, _) = file_store("r11_walk");
    assert!(matches!(store.walk("ghost", &|_| true), Err(StoreError::NotFound { .. })));
    assert_eq!(node_count(&raw), 0);
}

#[test]
fn appending_to_a_missing_root_is_an_error() {
    let (mut store, raw, _) = file_store("r11_append");
    let err = store
        .create_node(Placement::AppendChild, "ghost", "x", &note_context())
        .unwrap_err();
    assert!(matches!(err, StoreError::NotFound { .. }));
    assert_eq!(node_count(&raw), 0);
}
