//! R-25 Update context: the three context fields, updated_at and hash change; text does not.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::*;

#[test]
fn only_context_fields_change() {
    let mut store = memory_store();
    docmem(&mut store, "doc");
    let node = append(&mut store, "doc", "body");
    let context = Context::new("task", "lens-1", "v");
    let updated = store.update_context(&node, &context).unwrap();
    let stored = store.require(&node.id).unwrap();
    assert_eq!(stored, updated);

    assert_eq!(stored.context(), context);
    assert_ne!(stored.updated_at, node.updated_at);
    assert_ne!(stored.hash, node.hash);

    let mut expected = node.clone();
    expected.context_type = context.context_type.clone();
    expected.context_name = context.context_name.clone();
    expected.context_value = context.context_value.clone();
    expected.updated_at = stored.updated_at.clone();
    expected.hash = stored.hash.clone();
    assert_eq!(stored, expected);
}
