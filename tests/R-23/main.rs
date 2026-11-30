//! R-23 Optimistic lock: an update through a stale read fails and changes nothing.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::*;

#[test]
fn an_update_through_a_stale_read_fails() {
    let mut store = memory_store();
    docmem(&mut store, "doc");
    let node = append(&mut store, "doc", "original");
    let first = store.require(&node.id).unwrap();
    let second = store.require(&node.id).unwrap();

    store.update_content(&first, "from first").unwrap();
    let after_first = store.require(&node.id).unwrap();

    let err = store.update_content(&second, "from second").unwrap_err();
    assert!(matches!(&err, StoreError::OptimisticLock { id, deleted: false } if id == &node.id));
    assert_eq!(
        err.to_string(),
        format!("Optimistic lock failed for node {}: Another agent changed the node. Review the operation and try again.. The node was modified by another operation. Please read the current state and retry your update.", node.id)
    );
    let err = store.update_context(&second, &Context::new("task", "", "")).unwrap_err();
    assert!(matches!(&err, StoreError::OptimisticLock { deleted: false, .. }));
    assert_eq!(store.require(&node.id).unwrap(), after_first);
}

#[test]
fn an_update_of_a_node_deleted_since_its_read_fails() {
    let (mut store, raw, _) = file_store("r23_deleted");
    docmem(&mut store, "doc");
    let node = append(&mut store, "doc", "original");
    let read = store.require(&node.id).unwrap();
    raw.execute("DELETE FROM nodes WHERE id = ?1", [&node.id]).unwrap();

    let err = store.update_content(&read, "too late").unwrap_err();
    assert!(matches!(&err, StoreError::OptimisticLock { id, deleted: true } if id == &node.id));
    assert_eq!(
        err.to_string(),
        format!("Optimistic lock failed for node {}: Another agent deleted the node. The node was modified by another operation. Please read the current state and retry your update.", node.id)
    );
    assert!(store.find(&node.id).unwrap().is_none());
    assert_eq!(node_count(&raw), 1);
}
