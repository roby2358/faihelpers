//! R-12 Traversal only: serializing is a tree walk that generates no text.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;

#[test]
fn serializing_twice_gives_the_same_text_built_only_from_node_texts() {
    let mut store = memory_store();
    build_tree(&mut store, "doc", "first line\n  nested\nsecond\n  deeper\n    deepest\n");
    let once = store.serialize("doc").unwrap();
    let twice = store.serialize("doc").unwrap();
    assert_eq!(once, twice);
    let node_texts = texts(&store.nodes("doc").unwrap());
    let pieces: Vec<&str> = once.split("\n\n").collect();
    assert_eq!(pieces, ["first line", "nested", "second", "deeper", "deepest"]);
    assert!(pieces.iter().all(|p| node_texts.iter().any(|t| t == p)));
}
