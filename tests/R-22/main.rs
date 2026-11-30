//! R-22 Roots and children: roots() lists exactly the parentless nodes by created_at.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::*;

#[test]
fn roots_are_parentless_nodes_in_creation_order() {
    let mut store = memory_store();
    docmem(&mut store, "zeta");
    append(&mut store, "zeta", "child");
    docmem(&mut store, "alpha");
    append(&mut store, "alpha", "child");
    docmem(&mut store, "mu");

    let roots = store.roots().unwrap();
    let ids: Vec<&str> = roots.iter().map(|n| n.id.as_str()).collect();
    assert_eq!(ids, ["zeta", "alpha", "mu"]);
    assert!(roots.windows(2).all(|w| w[0].created_at < w[1].created_at));
    assert!(roots.iter().all(|n| n.parent_id.is_none()));
}

#[test]
fn children_of_a_missing_node_is_an_error() {
    let store = memory_store();
    assert!(matches!(store.children("ghost"), Err(StoreError::NotFound { .. })));
}
