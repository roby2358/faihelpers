//! R-29 Add summary: a new node takes the range's place and the range moves beneath it.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::*;

const ROW: &str = "
A
B
  B1
C
D
E
";

fn summary_context() -> Context {
    Context::new("summary", "", "")
}

#[test]
fn a_range_of_siblings_moves_under_the_summary_in_its_place() {
    let mut store = memory_store();
    let tree = build_tree(&mut store, "doc", ROW);
    let summary = store.add_summary(&tree.id("B"), &tree.id("D"), "B to D", &summary_context()).unwrap();
    assert_eq!(child_ids(&store, "doc"), [tree.id("A"), summary.id.clone(), tree.id("E")]);
    assert_eq!(child_ids(&store, &summary.id), [tree.id("B"), tree.id("C"), tree.id("D")]);
    assert_eq!(summary.text, "B to D");
    assert_eq!(summary.context(), summary_context());
    assert!(!summary.readonly);
    assert_eq!(store.require(&summary.id).unwrap(), summary);
    for text in ["B", "C", "D"] {
        let node = store.require(&tree.id(text)).unwrap();
        assert_eq!(node.hash, node.compute_hash());
    }
}

#[test]
fn a_single_node_range_is_summarized_in_place() {
    let mut store = memory_store();
    let tree = build_tree(&mut store, "doc", ROW);
    let summary = store.add_summary(&tree.id("C"), &tree.id("C"), "just C", &summary_context()).unwrap();
    assert_eq!(child_ids(&store, "doc"), [tree.id("A"), tree.id("B"), summary.id.clone(), tree.id("D"), tree.id("E")]);
    assert_eq!(child_ids(&store, &summary.id), [tree.id("C")]);
}

#[test]
fn reversed_unrelated_and_root_ranges_are_errors() {
    let (mut store, raw, _) = file_store("r29_errors");
    let tree = build_tree(&mut store, "doc", ROW);
    docmem(&mut store, "other");
    let before = snapshot(&raw);
    let err = store.add_summary(&tree.id("D"), &tree.id("B"), "s", &summary_context()).unwrap_err();
    assert!(matches!(err, StoreError::RangeReversed { .. }), "{err:?}");
    assert_eq!(err.to_string(), "Start node must come before or equal to end node in sibling order. Start index: 3, End index: 1");
    let err = store.add_summary(&tree.id("A"), &tree.id("B1"), "s", &summary_context()).unwrap_err();
    assert!(matches!(err, StoreError::DifferentParents { .. }), "{err:?}");
    assert_eq!(
        err.to_string(),
        format!("Start node and end node must have the same parent. Start node parent: doc, End node parent: {}", tree.id("B"))
    );
    let err = store.add_summary("doc", "doc", "s", &summary_context()).unwrap_err();
    assert!(matches!(err, StoreError::SummaryOfRoot { .. }), "{err:?}");
    assert_eq!(err.to_string(), "Cannot summarize root nodes");
    let err = store.add_summary("doc", "other", "s", &summary_context()).unwrap_err();
    assert!(matches!(err, StoreError::SummaryOfRoot { .. }), "{err:?}");
    let err = store.add_summary(&tree.id("A"), "ghost", "s", &summary_context()).unwrap_err();
    assert!(matches!(err, StoreError::NotFound { .. }), "{err:?}");
    assert_eq!(snapshot(&raw), before);
}
