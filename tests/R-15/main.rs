//! R-15 Node id generation: NODE_ID_LENGTH characters from NODE_ID_ALPHABET.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;

use faihelpers::node::{generate_node_id, NODE_ID_ALPHABET, NODE_ID_LENGTH};

#[test]
fn generated_ids_have_the_length_and_alphabet() {
    for _ in 0..10_000 {
        let id = generate_node_id();
        assert_eq!(id.chars().count(), NODE_ID_LENGTH);
        assert!(id.chars().all(|c| NODE_ID_ALPHABET.contains(c)), "bad id {id}");
    }
}

#[test]
fn created_nodes_get_generated_ids() {
    let mut store = memory_store();
    docmem(&mut store, "doc");
    let node = append(&mut store, "doc", "x");
    assert_eq!(node.id.chars().count(), NODE_ID_LENGTH);
    assert!(node.id.chars().all(|c| NODE_ID_ALPHABET.contains(c)));
}
