//! R-1 Global ids: a node id resolves across the whole store with no docmem named.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::Router;

#[test]
fn update_content_by_id_reaches_a_node_in_another_docmem() {
    let mut store = memory_store();
    docmem(&mut store, "first");
    append(&mut store, "first", "in first");
    docmem(&mut store, "second");
    let target = append(&mut store, "second", "in second");

    let read = store.require(&target.id).unwrap();
    store.update_content(&read, "changed").unwrap();

    let after = store.require(&target.id).unwrap();
    assert_eq!(after.text, "changed");
    assert_eq!(after.parent_id.as_deref(), Some("second"));
}

/// Ported from browser/js/test_command_router.html: one router reaches nodes in any docmem by id.
#[test]
fn one_router_reaches_nodes_in_any_docmem_by_id() {
    let mut bench = Bench::new();
    docmem(&mut bench.store, "router_test");
    docmem(&mut bench.store, "router_test_other");
    let mut router = Router::chat();
    router.begin_response();
    let there = bench.run(&mut router, "docmem_create_node", &["append-child", "router_test_other", "para", "", "", "there"]);
    let there_id = there.last_id.expect("created");
    let edited = bench.run(&mut router, "docmem_update_content", &[&there_id, "there edited"]);
    assert!(edited.success, "{}", edited.result);
    assert_eq!(bench.store.require(&there_id).unwrap().text, "there edited");
}
