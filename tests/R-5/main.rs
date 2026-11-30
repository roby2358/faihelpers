//! R-5 Readonly: a readonly node refuses content and context updates.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::*;

fn readonly_node(name: &str) -> (Store, String, rusqlite::Connection) {
    let (mut store, raw, _) = file_store(name);
    docmem(&mut store, "doc");
    let node = append(&mut store, "doc", "source text");
    raw.execute("UPDATE nodes SET readonly = 1 WHERE id = ?1", [&node.id]).unwrap();
    (store, node.id, raw)
}

#[test]
fn update_content_is_refused_and_changes_nothing() {
    let (mut store, id, _raw) = readonly_node("r5_content");
    let before = store.require(&id).unwrap();
    let err = store.update_content(&before, "rewritten").unwrap_err();
    assert!(matches!(&err, StoreError::Readonly { id: named } if named == &id));
    assert_eq!(err.to_string(), format!("Cannot update readonly node {id}"));
    assert_eq!(store.require(&id).unwrap(), before);
}

#[test]
fn update_context_is_refused_and_changes_nothing() {
    let (mut store, id, _raw) = readonly_node("r5_context");
    let before = store.require(&id).unwrap();
    let err = store.update_context(&before, &Context::new("task", "", "")).unwrap_err();
    assert!(matches!(&err, StoreError::Readonly { id: named } if named == &id));
    assert_eq!(store.require(&id).unwrap(), before);
}

#[test]
fn a_read_taken_before_the_node_became_readonly_is_refused() {
    let (mut store, raw, _) = file_store("r5_stale");
    docmem(&mut store, "doc");
    let node = append(&mut store, "doc", "source text");
    let stale = store.require(&node.id).unwrap();
    raw.execute("UPDATE nodes SET readonly = 1 WHERE id = ?1", [&node.id]).unwrap();
    let err = store.update_content(&stale, "rewritten").unwrap_err();
    assert!(matches!(&err, StoreError::Readonly { .. }));
    assert_eq!(store.require(&node.id).unwrap().text, "source text");
}
