//! R-24 Update content: text, token_count, updated_at and hash change; nothing else does.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;

#[test]
fn only_content_fields_change() {
    let mut store = memory_store();
    docmem(&mut store, "doc");
    let node = append(&mut store, "doc", "short");
    let updated = store.update_content(&node, "a much longer text").unwrap();
    let stored = store.require(&node.id).unwrap();
    assert_eq!(stored, updated);

    assert_eq!(stored.text, "a much longer text");
    assert_ne!(stored.token_count, node.token_count);
    assert_ne!(stored.updated_at, node.updated_at);
    assert_ne!(stored.hash, node.hash);

    let mut expected = node.clone();
    expected.text = stored.text.clone();
    expected.token_count = stored.token_count;
    expected.updated_at = stored.updated_at.clone();
    expected.hash = stored.hash.clone();
    assert_eq!(stored, expected);
}
