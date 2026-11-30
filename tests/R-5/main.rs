//! R-5 Readonly: a readonly node refuses content and context updates, and can still be
//! moved, copied, summarized and deleted.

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

#[test]
fn move_copy_add_summary_and_delete_succeed_on_a_readonly_node() {
    let (mut store, id, _raw) = readonly_node("r5_tree_ops");
    let other = append(&mut store, "doc", "other");
    store.move_node(Placement::After, &id, &other.id).unwrap();
    assert_eq!(child_ids(&store, "doc"), [other.id.clone(), id.clone()]);
    let copy = store.copy_node(Placement::AppendChild, &id, &other.id).unwrap();
    assert!(copy.readonly);
    let summary = store.add_summary(&id, &id, "s", &Context::new("summary", "", "")).unwrap();
    assert_eq!(store.require(&id).unwrap().parent_id, Some(summary.id));
    assert!(store.require(&id).unwrap().readonly);
    store.delete_subtree(&id).unwrap();
    assert_eq!(store.find(&id).unwrap(), None);
}
