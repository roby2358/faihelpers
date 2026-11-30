//! R-34 Expand to length: reverse breadth-first priority, cut at the first overflow, no orphans.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;

// Each text is CHARS_PER_TOKEN characters, one token; the root has none.
// Priority: root, B, A, E, D, C.
const TREE: &str = "
AAAA
  CCCC
  DDDD
BBBB
  EEEE
";

fn expand(budget: i64) -> (Vec<String>, usize) {
    let mut store = memory_store();
    build_tree(&mut store, "doc", TREE);
    let expansion = store.expand_to_length("doc", budget).unwrap();
    for node in &expansion.nodes {
        if let Some(parent) = &node.parent_id {
            assert!(expansion.nodes.iter().any(|n| &n.id == parent), "orphan {}", node.text);
        }
    }
    (texts(&expansion.nodes), expansion.total)
}

#[test]
fn a_budget_that_fits_everything_returns_the_whole_tree_in_preorder() {
    assert_eq!(expand(5), (vec!["", "AAAA", "CCCC", "DDDD", "BBBB", "EEEE"].into_iter().map(String::from).collect(), 6));
}

#[test]
fn a_budget_cut_mid_level_keeps_later_siblings_first() {
    let (nodes, total) = expand(3);
    assert_eq!(nodes, ["", "AAAA", "BBBB", "EEEE"]);
    assert_eq!(total, 6);
    let (nodes, _) = expand(4);
    assert_eq!(nodes, ["", "AAAA", "DDDD", "BBBB", "EEEE"]);
}

#[test]
fn a_zero_budget_keeps_only_what_costs_nothing() {
    assert_eq!(expand(0), (vec![String::new()], 6));
}

#[test]
fn the_cut_stops_at_the_first_node_that_does_not_fit() {
    // B is too big; the smaller nodes after it in priority are not taken around it.
    let mut store = memory_store();
    build_tree(&mut store, "doc", "AAAA\nBBBBBBBBBBBBBBBB\n");
    let expansion = store.expand_to_length("doc", 3).unwrap();
    assert_eq!(texts(&expansion.nodes), [""]);
    assert_eq!(expansion.total, 3);
}
