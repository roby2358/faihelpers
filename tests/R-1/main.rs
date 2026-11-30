//! R-1 Global ids: a node id resolves across the whole store with no docmem named.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;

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
