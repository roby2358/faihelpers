//! R-6 Context never null: all three context fields are present on every node.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::*;

#[test]
fn empty_name_and_value_are_accepted_by_both_creation_paths() {
    let mut store = memory_store();
    let root = store.create_root("doc", &Context::new("root", "", "")).unwrap();
    let child = store
        .create_node(Placement::AppendChild, "doc", "x", &Context::new("note", "", ""))
        .unwrap();
    for node in [root, child] {
        let stored = store.require(&node.id).unwrap();
        assert_eq!(stored.context_name, "");
        assert_eq!(stored.context_value, "");
    }
}

#[test]
fn toml_import_refuses_a_missing_context_and_accepts_empty_name_and_value() {
    let mut store = memory_store();
    let missing = "[doc]\nparent-node-id=\ncontent=\"\"";
    assert!(matches!(store.import_toml(missing).unwrap_err(), StoreError::MissingContext { .. }));
    assert!(store.find("doc").unwrap().is_none());
    store.import_toml("[doc]\nparent-node-id=\ncontext=\"root::\"").unwrap();
    assert_eq!(store.require("doc").unwrap().context(), Context::new("root", "", ""));
}

#[test]
fn the_database_refuses_a_null_context_field() {
    let (mut store, raw, _) = file_store("r6_null");
    docmem(&mut store, "doc");
    for column in ["context_type", "context_name", "context_value"] {
        let mut values = ["'note'", "''", "''"];
        let index = ["context_type", "context_name", "context_value"].iter().position(|c| *c == column).unwrap();
        values[index] = "NULL";
        let sql = format!(
            "INSERT INTO nodes (id, parent_id, text, order_value, token_count, created_at, updated_at, \
             context_type, context_name, context_value, readonly, hash) \
             VALUES ('n_{column}', 'doc', '', 1.0, 0, 't', 't', {}, {}, {}, 0, 'h')",
            values[0], values[1], values[2]
        );
        assert!(raw.execute(&sql, []).is_err(), "NULL {column} was accepted");
    }
    assert_eq!(node_count(&raw), 1);
}
