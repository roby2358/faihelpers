//! R-8 Summaries preserve: adding a summary deletes nothing and keeps every subtree.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::*;

const TREE: &str = "
A
  A1
    A2
B
  B1
C
";

#[test]
fn summarizing_nodes_with_children_adds_one_node_and_keeps_the_rest() {
    let mut store = memory_store();
    let tree = build_tree(&mut store, "doc", TREE);
    let before = store.nodes("doc").unwrap();
    let subtree_ids = |store: &Store, text: &str| -> Vec<String> {
        store.nodes(&tree.id(text)).unwrap().into_iter().map(|n| n.id).collect()
    };
    let a_subtree = subtree_ids(&store, "A");
    let b_subtree = subtree_ids(&store, "B");
    store.add_summary(&tree.id("A"), &tree.id("B"), "A and B", &Context::new("summary", "", "")).unwrap();
    assert_eq!(store.nodes("doc").unwrap().len(), before.len() + 1);
    for node in &before {
        let after = store.require(&node.id).unwrap();
        assert_eq!(after.text, node.text);
        assert_eq!(after.context(), node.context());
    }
    assert_eq!(subtree_ids(&store, "A"), a_subtree);
    assert_eq!(subtree_ids(&store, "B"), b_subtree);
}
