//! R-28 Copy node: a new subtree with new ids and the same shape, text, context and readonly.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::*;

use faihelpers::node::ORDER_STEP;

const SOURCE: &str = "
A
  C :: line:source:upload
    F
  D
  G
B
";

/// The shape of a subtree as (depth, text, context, readonly, token_count) in preorder.
fn shape(store: &Store, start: &str) -> Vec<(usize, String, Context, bool, i64)> {
    store
        .walk(start, &|_| true)
        .unwrap()
        .into_iter()
        .map(|v| (v.depth, v.node.text.clone(), v.node.context(), v.node.readonly, v.node.token_count))
        .collect()
}

fn ids(store: &Store, start: &str) -> Vec<String> {
    store.nodes(start).unwrap().into_iter().map(|n| n.id).collect()
}

#[test]
fn copy_within_a_docmem_keeps_shape_and_takes_new_ids() {
    let (mut store, raw, _) = file_store("r28_within");
    let tree = build_tree(&mut store, "doc", SOURCE);
    raw.execute("UPDATE nodes SET readonly = 1 WHERE id = ?1", [tree.id("C")]).unwrap();
    let copy = store.copy_node(Placement::After, &tree.id("A"), &tree.id("B")).unwrap();
    assert_eq!(child_ids(&store, "doc"), [tree.id("A"), tree.id("B"), copy.id.clone()]);
    assert_eq!(shape(&store, &copy.id), shape(&store, &tree.id("A")));
    let source_ids = ids(&store, &tree.id("A"));
    assert!(ids(&store, &copy.id).iter().all(|id| !source_ids.contains(id)));
    let copied_c = &store.children(&copy.id).unwrap()[0];
    assert!(copied_c.readonly);
    let orders: Vec<f64> = store.children(&copy.id).unwrap().iter().map(|n| n.order_value).collect();
    assert_eq!(orders, [ORDER_STEP, 2.0 * ORDER_STEP, 3.0 * ORDER_STEP]);
    for node in store.nodes(&copy.id).unwrap() {
        assert_eq!(node.hash, node.compute_hash());
    }
}

#[test]
fn copy_into_another_docmem() {
    let mut store = memory_store();
    let tree = build_tree(&mut store, "doc", SOURCE);
    docmem(&mut store, "other");
    let copy = store.copy_node(Placement::AppendChild, &tree.id("A"), "other").unwrap();
    assert_eq!(copy.parent_id.as_deref(), Some("other"));
    assert_eq!(shape(&store, &copy.id), shape(&store, &tree.id("A")));
    assert_eq!(store.root_of(&copy.id).unwrap().id, "other");
    assert_eq!(store.nodes("doc").unwrap().len(), 7);
}

#[test]
fn copy_under_its_own_descendant_copies_the_source_as_it_stood() {
    let mut store = memory_store();
    let tree = build_tree(&mut store, "doc", SOURCE);
    let source_shape = shape(&store, &tree.id("A"));
    let copy = store.copy_node(Placement::AppendChild, &tree.id("A"), &tree.id("F")).unwrap();
    assert_eq!(copy.parent_id, Some(tree.id("F")));
    assert_eq!(shape(&store, &copy.id), source_shape);
    assert_eq!(store.nodes("doc").unwrap().len(), 7 + source_shape.len());
}

#[test]
fn a_missing_source_or_target_is_an_error() {
    let mut store = memory_store();
    let tree = build_tree(&mut store, "doc", SOURCE);
    let err = store.copy_node(Placement::AppendChild, "ghost", &tree.id("A")).unwrap_err();
    assert!(matches!(err, StoreError::NotFound { .. }));
    let err = store.copy_node(Placement::Before, &tree.id("A"), "ghost").unwrap_err();
    assert!(matches!(err, StoreError::NotFound { .. }));
    let err = store.copy_node(Placement::Before, &tree.id("A"), "doc").unwrap_err();
    assert!(matches!(err, StoreError::AnchorIsRoot { .. }));
    assert_eq!(store.nodes("doc").unwrap().len(), 7);
}
