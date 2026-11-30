//! R-66 Chat session creation: a root with context chat_session:date:<now> and no children.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::chat::create_chat_session;

#[test]
fn a_chat_session_is_a_root_dated_now_with_no_children() {
    let mut store = memory_store();
    let root = create_chat_session(&mut store, "chat_new").unwrap();
    let stored = store.require("chat_new").unwrap();
    assert_eq!(stored, root);
    assert_eq!(root.parent_id, None);
    assert_eq!(root.text, "");
    assert_eq!((root.context_type.as_str(), root.context_name.as_str()), ("chat_session", "date"));
    // The step clock's first reading: the date is the time of creation.
    assert_eq!(root.context_value, "2026-12-03T00:00:00.000Z");
    assert!(store.children("chat_new").unwrap().is_empty());
}

#[test]
fn a_chat_id_that_is_taken_is_refused() {
    let mut store = memory_store();
    docmem(&mut store, "taken");
    assert!(create_chat_session(&mut store, "taken").is_err());
}
