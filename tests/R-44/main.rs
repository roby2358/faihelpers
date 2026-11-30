//! R-44 Renumber on exhaustion: when a computed order equals a bound, the parent's children
//! are renumbered, for create, move and copy alike.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::*;

use faihelpers::node::ORDER_STEP;

/// Inserts after the same anchor until the gap runs out; returns the inserted ids, newest first.
fn exhaust(store: &mut Store, anchor: &Node, end: &Node) -> Vec<String> {
    let mut inserted = Vec::new();
    for i in 0..200 {
        let node = store.create_node(Placement::After, &anchor.id, &format!("n{i}"), &note_context()).unwrap();
        inserted.insert(0, node.id);
        if store.require(&end.id).unwrap().order_value != end.order_value {
            return inserted;
        }
    }
    panic!("no renumbering after 200 inserts");
}

#[test]
fn exhausted_gap_renumbers_and_places_the_node() {
    let mut store = memory_store();
    docmem(&mut store, "doc");
    let anchor = append(&mut store, "doc", "anchor");
    let end = append(&mut store, "doc", "end");
    let inserted = exhaust(&mut store, &anchor, &end);

    let expected_ids = [vec![anchor.id.clone()], inserted.clone(), vec![end.id.clone()]].concat();
    let children = store.children("doc").unwrap();
    assert_eq!(children.iter().map(|n| n.id.clone()).collect::<Vec<_>>(), expected_ids);
    // Every node but the one just placed sits on the ORDER_STEP grid.
    for (i, child) in children.iter().enumerate().filter(|(i, _)| *i != 1) {
        let slot = if i == 0 { 1 } else { i };
        assert_eq!(child.order_value, slot as f64 * ORDER_STEP, "child {i}");
        assert_eq!(child.hash, child.compute_hash());
    }
    assert!(children[0].order_value < children[1].order_value);
    assert!(children[1].order_value < children[2].order_value);

    let one_more = store.create_node(Placement::After, &anchor.id, "more", &note_context()).unwrap();
    assert_eq!(child_ids(&store, "doc")[1], one_more.id);
}

#[test]
fn a_failed_insert_leaves_no_renumbering() {
    let (mut store, raw, _) = file_store("r44_rollback");
    docmem(&mut store, "doc");
    let anchor = append(&mut store, "doc", "anchor");
    let end = append(&mut store, "doc", "end");
    exhaust(&mut store, &anchor, &end);
    // Exhaust the gap once more, recording the state before each insert, then make the
    // insert that triggers the renumber fail after the renumber has been written.
    raw.execute_batch(
        "CREATE TRIGGER refuse_boom BEFORE INSERT ON nodes WHEN NEW.text = 'boom' \
         BEGIN SELECT RAISE(ABORT, 'forced failure'); END;",
    )
    .unwrap();
    for i in 0..200 {
        let before = store.children("doc").unwrap();
        match store.create_node(Placement::After, &anchor.id, "boom", &note_context()) {
            Err(StoreError::Database(_)) => {}
            other => panic!("expected the forced failure, got {other:?}"),
        }
        assert_eq!(store.children("doc").unwrap(), before, "attempt {i}");
        let probe = store.create_node(Placement::After, &anchor.id, &format!("p{i}"), &note_context()).unwrap();
        let renumbered = store.require(&end.id).unwrap().order_value
            != before.last().unwrap().order_value;
        if renumbered {
            assert_eq!(child_ids(&store, "doc")[1], probe.id);
            return;
        }
    }
    panic!("no renumbering reached");
}

#[test]
fn a_move_into_an_exhausted_gap_renumbers_and_places_the_node() {
    let (mut store, raw, _) = file_store("r44_move");
    let tree = build_tree(&mut store, "doc", "anchor\nend\nmover\n");
    squeeze_gap(&raw, &tree.id("anchor"), &tree.id("end"));
    // The mover is itself one of the renumbered siblings.
    let moved = store.move_node(Placement::After, &tree.id("mover"), &tree.id("anchor")).unwrap();
    assert_eq!(child_ids(&store, "doc"), [tree.id("anchor"), tree.id("mover"), tree.id("end")]);
    assert_eq!(store.require(&tree.id("anchor")).unwrap().order_value, ORDER_STEP);
    assert_eq!(store.require(&tree.id("end")).unwrap().order_value, 2.0 * ORDER_STEP);
    assert_eq!(store.require(&moved.id).unwrap(), moved);
}

#[test]
fn a_copy_into_an_exhausted_gap_renumbers_and_places_the_copy() {
    let (mut store, raw, _) = file_store("r44_copy");
    let tree = build_tree(&mut store, "doc", "anchor\nend\nsection\n  source\n");
    squeeze_gap(&raw, &tree.id("anchor"), &tree.id("end"));
    let copy = store.copy_node(Placement::After, &tree.id("source"), &tree.id("anchor")).unwrap();
    assert_eq!(child_ids(&store, "doc"), [tree.id("anchor"), copy.id.clone(), tree.id("end"), tree.id("section")]);
    assert_eq!(store.require(&tree.id("anchor")).unwrap().order_value, ORDER_STEP);
    assert_eq!(store.require(&tree.id("end")).unwrap().order_value, 2.0 * ORDER_STEP);
}
