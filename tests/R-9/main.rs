//! R-9 Summary stands in: expansion does not descend into a summary other than its start.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;

const TREE: &str = "
S1 :: summary:range:a
  hidden one
    hidden deep
  hidden two
open
  visible
";

#[test]
fn expanding_above_a_summary_leaves_out_its_children() {
    let mut store = memory_store();
    let tree = build_tree(&mut store, "doc", TREE);
    let expansion = store.expand_to_length("doc", 1_000_000).unwrap();
    assert_eq!(texts(&expansion.nodes), ["", "S1", "open", "visible"]);
    assert_eq!(expansion.total, 4);
    assert!(expansion.nodes.iter().all(|n| n.id != tree.id("hidden one")));
}

#[test]
fn expanding_from_the_summary_shows_its_children() {
    let mut store = memory_store();
    let tree = build_tree(&mut store, "doc", TREE);
    let expansion = store.expand_to_length(&tree.id("S1"), 1_000_000).unwrap();
    assert_eq!(texts(&expansion.nodes), ["S1", "hidden one", "hidden deep", "hidden two"]);
    assert_eq!(expansion.total, 4);
}

#[test]
fn a_summary_below_the_start_summary_still_stands_in() {
    let mut store = memory_store();
    let tree = build_tree(&mut store, "doc", "S1 :: summary::\n  S2 :: summary::\n    deep\n  plain\n");
    let expansion = store.expand_to_length(&tree.id("S1"), 1_000_000).unwrap();
    assert_eq!(texts(&expansion.nodes), ["S1", "S2", "plain"]);
}
