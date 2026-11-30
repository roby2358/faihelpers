//! R-20 Order interpolation: ORDER_WEIGHT into the gap from its lower side; ORDER_STEP past an open end.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::*;

use faihelpers::node::{ORDER_STEP, ORDER_WEIGHT};

fn three_siblings(store: &mut Store) -> Vec<Node> {
    docmem(store, "doc");
    (0..3).map(|i| append(store, "doc", &format!("s{i}"))).collect()
}

#[test]
fn before_with_a_previous_sibling() {
    let mut store = memory_store();
    let s = three_siblings(&mut store);
    let node = store.create_node(Placement::Before, &s[1].id, "x", &note_context()).unwrap();
    let expected = s[0].order_value + (s[1].order_value - s[0].order_value) * ORDER_WEIGHT;
    assert_eq!(node.order_value, expected);
}

#[test]
fn after_with_a_next_sibling() {
    let mut store = memory_store();
    let s = three_siblings(&mut store);
    let node = store.create_node(Placement::After, &s[1].id, "x", &note_context()).unwrap();
    let expected = s[1].order_value + (s[2].order_value - s[1].order_value) * ORDER_WEIGHT;
    assert_eq!(node.order_value, expected);
}

#[test]
fn before_the_first_sibling() {
    let mut store = memory_store();
    let s = three_siblings(&mut store);
    let node = store.create_node(Placement::Before, &s[0].id, "x", &note_context()).unwrap();
    assert_eq!(node.order_value, s[0].order_value - ORDER_STEP);
}

#[test]
fn after_the_last_sibling() {
    let mut store = memory_store();
    let s = three_siblings(&mut store);
    let node = store.create_node(Placement::After, &s[2].id, "x", &note_context()).unwrap();
    assert_eq!(node.order_value, s[2].order_value + ORDER_STEP);
}

#[test]
fn a_run_of_inserts_each_after_the_previous_stays_in_order() {
    let mut store = memory_store();
    let s = three_siblings(&mut store);
    let mut previous = s[0].clone();
    let mut run = Vec::new();
    for i in 0..3 {
        let node = store.create_node(Placement::After, &previous.id, &format!("r{i}"), &note_context()).unwrap();
        run.push(node.id.clone());
        previous = node;
    }
    let expected = [vec![s[0].id.clone()], run, vec![s[1].id.clone(), s[2].id.clone()]].concat();
    assert_eq!(child_ids(&store, "doc"), expected);
}
