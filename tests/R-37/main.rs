//! R-37 Focus: the in-memory registry holds one focus node per docmem; a reader clears a stale one.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::*;

#[test]
fn set_get_and_clear() {
    let mut focus = FocusRegistry::new();
    assert_eq!(focus.get("doc"), None);
    focus.set("doc", "n1");
    focus.set("other", "n2");
    focus.set("doc", "n3");
    assert_eq!(focus.get("doc"), Some("n3"));
    assert_eq!(focus.get("other"), Some("n2"));
    focus.clear("doc");
    assert_eq!(focus.get("doc"), None);
    assert_eq!(focus.get("other"), Some("n2"));
}

#[test]
fn a_reader_uses_the_focus_node_while_it_exists() {
    let mut store = memory_store();
    let tree = build_tree(&mut store, "doc", "a\n  b\n");
    let mut focus = FocusRegistry::new();
    assert_eq!(focus.resolve(&store, "doc").unwrap(), "doc");
    focus.set("doc", &tree.id("b"));
    assert_eq!(focus.resolve(&store, "doc").unwrap(), tree.id("b"));
    assert_eq!(focus.get("doc"), Some(tree.id("b").as_str()));
}

#[test]
fn a_reader_that_finds_the_focus_node_deleted_clears_it_and_uses_the_root() {
    let mut store = memory_store();
    let tree = build_tree(&mut store, "doc", "a\n  b\n");
    let mut focus = FocusRegistry::new();
    focus.set("doc", &tree.id("b"));
    store.delete_subtree(&tree.id("a")).unwrap();
    assert_eq!(focus.get("doc"), Some(tree.id("b").as_str()));
    assert_eq!(focus.resolve(&store, "doc").unwrap(), "doc");
    assert_eq!(focus.get("doc"), None);
}
