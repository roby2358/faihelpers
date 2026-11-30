//! R-67 Message list: for a fixed small store, the list matches a stored fixture: the six
//! parts in order, the roster without chats, docmems by last update, summaries as tool-call
//! pairs, focus used without a read-set and ignored with one.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use std::path::PathBuf;

use common::*;
use faihelpers::chat::{message_list, ChatView};
use faihelpers::{FocusRegistry, Store};
use serde_json::Value;

fn here() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/R-67")
}

/// The seeded root prompt, then store.toml (a lens, a docmem with a summary, a docmem to
/// focus, another chat, a task docmem, and the chat under test), then an edit that makes
/// the story the most recently updated docmem. Every id and timestamp is fixed.
fn fixed_store() -> (Store, FocusRegistry) {
    let mut store = memory_store();
    store.seed().unwrap();
    let dump = std::fs::read_to_string(here().join("store.toml")).unwrap();
    store.import_dump(&dump).unwrap();
    let ch1 = store.require("ch1").unwrap();
    store.update_content(&ch1, "Chapter one, revised.").unwrap();
    let mut focus = FocusRegistry::new();
    focus.set("notes", "n2");
    (store, focus)
}

/// Compares against the fixture; on a difference, writes the actual list beside the
/// test binary's temp files and names it in the panic.
fn assert_matches_fixture(actual: &[Value], fixture: &str) {
    let expected: Value = serde_json::from_str(&std::fs::read_to_string(here().join(fixture)).unwrap()).unwrap();
    let actual = Value::Array(actual.to_vec());
    if actual != expected {
        let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(fixture);
        std::fs::write(&out, serde_json::to_string_pretty(&actual).unwrap() + "\n").unwrap();
        panic!("message list differs from tests/R-67/{fixture}; actual written to {}", out.display());
    }
}

#[test]
fn without_a_read_set_every_non_chat_docmem_is_shown_from_its_focus() {
    let (store, mut focus) = fixed_store();
    let view = ChatView { chat_id: "talk".to_string(), read_set: None, lens: Some("lens-voice".to_string()) };
    let list = message_list(&store, &mut focus, &view).unwrap();
    assert_matches_fixture(&list, "expected_all.json");
}

#[test]
fn with_a_read_set_each_id_is_shown_from_that_node_and_focus_is_ignored() {
    let (store, mut focus) = fixed_store();
    let read_set = ["tasks", "ch2", "no-such-node", "notes"].map(String::from).to_vec();
    let view = ChatView { chat_id: "talk".to_string(), read_set: Some(read_set), lens: Some("lens-voice".to_string()) };
    let list = message_list(&store, &mut focus, &view).unwrap();
    assert_matches_fixture(&list, "expected_read_set.json");
}

#[test]
fn a_missing_lens_and_a_missing_root_prompt_are_left_out() {
    let (mut store, mut focus) = fixed_store();
    store.delete_subtree("root-prompt").unwrap();
    let view = ChatView { chat_id: "talk".to_string(), read_set: None, lens: Some("gone".to_string()) };
    let list = message_list(&store, &mut focus, &view).unwrap();
    assert!(list[0]["content"].as_str().unwrap().starts_with("\n# Tools and Commands\n"));
    assert!(list[1]["content"].as_str().unwrap().starts_with("$ System.docmem_roots()"));
}
