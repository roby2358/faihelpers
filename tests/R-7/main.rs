//! R-7 Sibling order: children are read in ascending order_value.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::*;

#[test]
fn mixed_inserts_read_back_ascending() {
    let mut store = memory_store();
    docmem(&mut store, "doc");
    let b = append(&mut store, "doc", "b");
    let d = append(&mut store, "doc", "d");
    store.create_node(Placement::Before, &b.id, "a", &note_context()).unwrap();
    store.create_node(Placement::After, &b.id, "c", &note_context()).unwrap();
    store.create_node(Placement::After, &d.id, "e", &note_context()).unwrap();
    store.create_node(Placement::Before, &d.id, "c2", &note_context()).unwrap();

    let children = store.children("doc").unwrap();
    let texts: Vec<&str> = children.iter().map(|n| n.text.as_str()).collect();
    assert_eq!(texts, ["a", "b", "c", "c2", "d", "e"]);
    assert!(children.windows(2).all(|w| w[0].order_value < w[1].order_value));}
