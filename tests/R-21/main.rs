//! R-21 Find and require.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::*;

#[test]
fn find_returns_the_node_or_nothing() {
    let mut store = memory_store();
    let root = docmem(&mut store, "doc");
    assert_eq!(store.find("doc").unwrap(), Some(root));
    assert_eq!(store.find("ghost").unwrap(), None);
}

#[test]
fn require_returns_the_node_or_the_not_found_error() {
    let mut store = memory_store();
    let root = docmem(&mut store, "doc");
    assert_eq!(store.require("doc").unwrap(), root);
    let err = store.require("ghost").unwrap_err();
    assert!(matches!(&err, StoreError::NotFound { id } if id == "ghost"));
    assert_eq!(err.to_string(), "Node ghost not found");
}
