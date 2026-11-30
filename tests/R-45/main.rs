//! R-45 One chat test: a docmem is a chat exactly when its root has context_type chat_session;
//! the roster and the expansion filter both use that test, never the id prefix.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::chat::{is_chat, message_list, ChatView};
use faihelpers::{Context, FocusRegistry};

#[test]
fn a_chat_session_root_is_a_chat() {
    let mut store = memory_store();
    let root = store.create_root("anything", &Context::new("chat_session", "date", "x")).unwrap();
    assert!(is_chat(&root));
}

#[test]
fn a_non_root_and_other_root_types_are_not_chats() {
    let mut store = memory_store();
    store.create_root("chat_parent", &Context::new("chat_session", "date", "x")).unwrap();
    let child = store
        .create_node(faihelpers::Placement::AppendChild, "chat_parent", "", &Context::new("chat_session", "date", "x"))
        .unwrap();
    let tasks = store.create_root("chat_tasks", &Context::new("task_list", "l", "t")).unwrap();
    assert!(!is_chat(&child));
    assert!(!is_chat(&tasks));
}

#[test]
fn the_context_type_decides_the_roster_and_the_context_not_the_prefix() {
    let mut store = memory_store();
    store.create_root("talk", &Context::new("chat_session", "date", "x")).unwrap();
    append(&mut store, "talk", "hidden chat text");
    docmem(&mut store, "chat_lookalike");
    append(&mut store, "chat_lookalike", "shown docmem text");
    let view = ChatView { chat_id: "talk".to_string(), read_set: None, lens: None };
    let messages = message_list(&store, &mut FocusRegistry::new(), &view).unwrap();
    let system: Vec<&str> =
        messages.iter().filter(|m| m["role"] == "system").map(|m| m["content"].as_str().unwrap()).collect();
    let roster = system.iter().find(|c| c.starts_with("$ System.docmem_roots()")).unwrap();
    assert_eq!(*roster, "$ System.docmem_roots()\n\nchat_lookalike");
    assert!(system.iter().any(|c| c.contains("shown docmem text")));
    assert!(!system.iter().any(|c| c.contains("hidden chat text")));
}
