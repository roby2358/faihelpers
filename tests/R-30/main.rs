//! R-30 Preorder walk: parents before children, siblings in order, no descent where the test says no.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::*;

#[test]
fn the_walk_visits_in_preorder_and_honours_the_descend_test() {
    let mut store = memory_store();
    let tree = build_tree(&mut store, "doc", "A\n  C\n    F\n  D\nB\n  E\n");
    let stop = tree.id("C");
    let visits = store.walk("doc", &|n: &Node| n.id != stop).unwrap();
    let seen: Vec<(String, usize)> = visits.iter().map(|v| (v.node.text.clone(), v.depth)).collect();
    let expected = [("", 0), ("A", 1), ("C", 2), ("D", 2), ("B", 1), ("E", 2)];
    assert_eq!(seen, expected.map(|(t, d)| (t.to_string(), d)));
    // A stopped node is still yielded with its children, which are not visited.
    let c = visits.iter().find(|v| v.node.id == stop).unwrap();
    assert_eq!(texts(&c.children), ["F"]);
    let a = visits.iter().find(|v| v.node.text == "A").unwrap();
    assert_eq!(texts(&a.children), ["C", "D"]);
}

#[test]
fn walking_a_missing_start_is_an_error() {
    let store = memory_store();
    assert!(matches!(store.walk("ghost", &|_| true), Err(StoreError::NotFound { .. })));
}
