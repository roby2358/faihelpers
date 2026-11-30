//! R-13 Schema: the nodes table, its index, WAL mode and the enforced parent foreign key.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;

#[test]
fn table_and_index_exist() {
    let (_store, raw, _) = file_store("r13_table");
    let columns: Vec<String> = raw
        .prepare("SELECT name FROM pragma_table_info('nodes') ORDER BY cid")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(
        columns,
        ["id", "parent_id", "text", "order_value", "token_count", "created_at", "updated_at",
         "context_type", "context_name", "context_value", "readonly", "hash"]
    );
    let indexed: Vec<String> = raw
        .prepare("SELECT ii.name FROM pragma_index_list('nodes') il, pragma_index_info(il.name) ii \
                  WHERE il.origin = 'c' ORDER BY ii.seqno")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(indexed, ["parent_id", "order_value"]);
}

#[test]
fn journal_mode_is_wal() {
    let (_store, raw, _) = file_store("r13_wal");
    let mode: String = raw.query_row("PRAGMA journal_mode", [], |r| r.get(0)).unwrap();
    assert_eq!(mode, "wal");
}

#[test]
fn an_orphan_row_is_refused() {
    let (mut store, raw, _) = file_store("r13_orphan");
    docmem(&mut store, "doc");
    let declared: (String, String, String) = raw
        .query_row("SELECT \"table\", \"from\", \"to\" FROM pragma_foreign_key_list('nodes')", [], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .unwrap();
    assert_eq!(declared, ("nodes".to_string(), "parent_id".to_string(), "id".to_string()));
    // Enforcement is per connection; the store turns it on for its own, and this
    // second connection does the same to show the declared key refuses an orphan.
    raw.execute_batch("PRAGMA foreign_keys = ON").unwrap();
    let sql = "INSERT INTO nodes (id, parent_id, text, order_value, token_count, created_at, updated_at, \
               context_type, context_name, context_value, readonly, hash) \
               VALUES ('orphan', 'nowhere', '', 1.0, 0, 't', 't', 'note', '', '', 0, 'h')";
    assert!(raw.execute(sql, []).is_err());
    assert!(store.find("orphan").unwrap().is_none());
}
