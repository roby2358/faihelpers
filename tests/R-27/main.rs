//! R-27 Move node: legal moves change only parent, order, updated_at and hash; illegal ones change nothing.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::*;

const SAMPLE: &str = "
A
  C
    F
  D
B
  E
";

/// The node with the fields a move may change copied from the moved version.
fn only_placement_changed(before: &Node, after: &Node) {
    let mut expected = before.clone();
    expected.parent_id = after.parent_id.clone();
    expected.order_value = after.order_value;
    expected.updated_at = after.updated_at.clone();
    expected.hash = after.hash.clone();
    assert_eq!(after, &expected);
    assert_ne!(after.updated_at, before.updated_at);
    assert_eq!(after.hash, after.compute_hash());
}

#[test]
fn append_child_moves_the_node_last_under_the_target() {
    let mut store = memory_store();
    let tree = build_tree(&mut store, "doc", SAMPLE);
    let before = store.require(&tree.id("E")).unwrap();
    let moved = store.move_node(Placement::AppendChild, &tree.id("E"), &tree.id("A")).unwrap();
    assert_eq!(moved.parent_id, Some(tree.id("A")));
    assert_eq!(child_ids(&store, &tree.id("A")), [tree.id("C"), tree.id("D"), tree.id("E")]);
    assert!(store.children(&tree.id("B")).unwrap().is_empty());
    only_placement_changed(&before, &store.require(&tree.id("E")).unwrap());
}

#[test]
fn before_and_after_move_beside_the_target_with_the_subtree() {
    let mut store = memory_store();
    let tree = build_tree(&mut store, "doc", SAMPLE);
    let before_c = store.require(&tree.id("C")).unwrap();
    store.move_node(Placement::After, &tree.id("C"), &tree.id("E")).unwrap();
    store.move_node(Placement::Before, &tree.id("D"), &tree.id("E")).unwrap();
    assert_eq!(child_ids(&store, &tree.id("B")), [tree.id("D"), tree.id("E"), tree.id("C")]);
    assert_eq!(child_ids(&store, &tree.id("C")), [tree.id("F")]);
    only_placement_changed(&before_c, &store.require(&tree.id("C")).unwrap());
}

#[test]
fn illegal_moves_are_refused_and_change_nothing() {
    let (mut store, raw, _) = file_store("r27_illegal");
    let tree = build_tree(&mut store, "doc", SAMPLE);
    let other = build_tree(&mut store, "other", "X\n");
    let before = snapshot(&raw);
    let a = tree.id("A");
    for placement in [Placement::AppendChild, Placement::Before, Placement::After] {
        let err = store.move_node(placement, &a, &a).unwrap_err();
        assert!(matches!(err, StoreError::MoveOntoSelf { .. }), "{placement:?} onto self: {err:?}");
        let word = match placement {
            Placement::AppendChild => "a child of",
            Placement::Before => "before",
            Placement::After => "after",
        };
        assert_eq!(err.to_string(), format!("Cannot move a node to be {word} itself"));
        let err = store.move_node(placement, &a, &other.id("X")).unwrap_err();
        assert!(matches!(err, StoreError::CrossDocmem { .. }), "{placement:?} across docmems: {err:?}");
    }
    let err = store.move_node(Placement::AppendChild, &a, &tree.id("F")).unwrap_err();
    assert_eq!(err.to_string(), "Cannot move a node to be a child of one of its descendants");
    for placement in [Placement::Before, Placement::After] {
        let err = store.move_node(placement, &a, "doc").unwrap_err();
        assert!(matches!(err, StoreError::MoveBesideRoot { .. }), "beside a root: {err:?}");
        let word = if placement == Placement::Before { "before" } else { "after" };
        assert_eq!(err.to_string(), format!("Cannot move a node to be {word} root node"));
        let err = store.move_node(placement, &a, &tree.id("C")).unwrap_err();
        assert_eq!(err.to_string(), "Cannot move a node to be a sibling of its own child", "beside own child");
        let err = store.move_node(placement, &a, &tree.id("F")).unwrap_err();
        assert_eq!(err.to_string(), "Cannot move a node to be a sibling of a descendant", "beside a descendant");
    }
    let err = store.move_node(Placement::AppendChild, "doc", &tree.id("B")).unwrap_err();
    assert_eq!(err.to_string(), "Cannot move a node to be a child of one of its descendants", "a root under its own node");
    assert_eq!(snapshot(&raw), before);
}

#[test]
fn a_missing_node_or_target_is_an_error() {
    let mut store = memory_store();
    let tree = build_tree(&mut store, "doc", SAMPLE);
    let err = store.move_node(Placement::AppendChild, "ghost", &tree.id("A")).unwrap_err();
    assert!(matches!(err, StoreError::NotFound { .. }));
    let err = store.move_node(Placement::After, &tree.id("A"), "ghost").unwrap_err();
    assert!(matches!(err, StoreError::NotFound { .. }));
}
