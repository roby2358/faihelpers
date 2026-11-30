//! R-33 Structure: one line per node, two spaces per depth, a dash, the metadata line.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;

use faihelpers::node::metadata_line;

#[test]
fn a_three_level_tree_gives_indented_metadata_lines() {
    let mut store = memory_store();
    let tree = build_tree(&mut store, "doc", "A :: task:lens:x\n  C\n    F\nB\n");
    let line = |id: &str| metadata_line(&store.require(id).unwrap());
    let expected = [
        format!("- {}", line("doc")),
        format!("  - {}", line(&tree.id("A"))),
        format!("    - {}", line(&tree.id("C"))),
        format!("      - {}", line(&tree.id("F"))),
        format!("  - {}", line(&tree.id("B"))),
    ]
    .join("\n");
    assert_eq!(store.structure("doc").unwrap(), expected);
    assert!(expected.contains(" task:lens:x "));
}
