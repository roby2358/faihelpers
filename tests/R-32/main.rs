//! R-32 Serialize: texts in preorder, no root, no blank text, one blank line between.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::*;

const TREE: &str = "
A
  C
  blank
B
";

#[test]
fn from_a_root_the_root_text_is_left_out_and_blank_nodes_skipped() {
    let (mut store, raw, _) = file_store("r32_root");
    let tree = build_tree(&mut store, "doc", TREE);
    raw.execute("UPDATE nodes SET text = 'ROOT TEXT' WHERE id = 'doc'", []).unwrap();
    raw.execute("UPDATE nodes SET text = '  \n\t ' WHERE id = ?1", [tree.id("blank")]).unwrap();
    store.create_node(Placement::AppendChild, &tree.id("B"), "", &note_context()).unwrap();
    assert_eq!(store.serialize("doc").unwrap(), "A\n\nC\n\nB");
}

#[test]
fn from_an_interior_node_its_own_text_is_included() {
    let mut store = memory_store();
    let tree = build_tree(&mut store, "doc", TREE);
    assert_eq!(store.serialize(&tree.id("A")).unwrap(), "A\n\nC\n\nblank");
}
