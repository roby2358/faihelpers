//! R-3 Tree shape: every non-root has an existing parent and every chain ends at a root.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::*;

use std::collections::{HashMap, HashSet};

use rusqlite::Connection;

type Step<'a> = Box<dyn Fn(&mut Store) -> Result<(), StoreError> + 'a>;

fn assert_tree_shape(raw: &Connection) {
    let mut stmt = raw.prepare("SELECT id, parent_id FROM nodes").unwrap();
    let parents: HashMap<String, Option<String>> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    for start in parents.keys() {
        let mut seen = HashSet::new();
        let mut id = start.clone();
        while let Some(parent) = parents.get(&id).unwrap_or_else(|| panic!("{id} has no row")).clone() {
            assert!(seen.insert(id.clone()), "cycle through {id}");
            id = parent;
        }
    }
}

#[test]
fn a_sequence_of_tree_operations_keeps_the_shape() {
    let (mut store, raw, _) = file_store("r3_sequence");
    let tree = build_tree(&mut store, "doc", "A\n  C\n    F\n  D\nB\n  E\n");
    docmem(&mut store, "other");
    assert_tree_shape(&raw);
    let steps: Vec<Step> = vec![
        Box::new(|s| s.move_node(Placement::AppendChild, &tree.id("B"), &tree.id("F")).map(|_| ())),
        Box::new(|s| s.move_node(Placement::AppendChild, &tree.id("A"), &tree.id("E")).map(|_| ())),
        Box::new(|s| s.move_node(Placement::Before, &tree.id("A"), &tree.id("C")).map(|_| ())),
        Box::new(|s| s.copy_node(Placement::AppendChild, &tree.id("A"), &tree.id("E")).map(|_| ())),
        Box::new(|s| s.copy_node(Placement::AppendChild, &tree.id("A"), "other").map(|_| ())),
        Box::new(|s| s.add_summary(&tree.id("C"), &tree.id("D"), "s", &Context::new("summary", "", "")).map(|_| ())),
        Box::new(|s| s.move_node(Placement::After, &tree.id("D"), &tree.id("A")).map(|_| ())),
        Box::new(|s| s.delete_subtree(&tree.id("C")).map(|_| ())),
        Box::new(|s| s.create_node(Placement::Before, &tree.id("A"), "new", &note_context()).map(|_| ())),
        // A copy of doc under another root id: every interior id collides and is replaced.
        Box::new(|s| {
            let text = s.export_toml("doc")?.replace("[doc]", "[doc2]").replace("parent-node-id=doc\n", "parent-node-id=doc2\n");
            s.import_toml(&text).map(|_| ())
        }),
        Box::new(|s| s.import_toml(&s.export_toml("other")?).map(|_| ())),
    ];
    for (i, step) in steps.iter().enumerate() {
        let _ = step(&mut store);
        assert_tree_shape(&raw);
        assert!(store.nodes("doc").is_ok(), "step {i}");
    }
}
