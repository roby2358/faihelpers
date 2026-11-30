//! R-41 Seeding: a seed docmem is created when its root is absent and left alone when present.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::*;

#[test]
fn a_fresh_store_gets_the_root_prompt() {
    let mut store = memory_store();
    store.seed().unwrap();
    assert_eq!(child_ids(&store, "root-prompt"), ["fairoot"]);
    let prompt = store.require("fairoot").unwrap();
    assert_eq!(prompt.context(), Context::new("prompt", "purpose", "text"));
    assert_eq!(prompt.text, SHIPPED_ROOT_PROMPT);
}

#[test]
fn seeding_twice_leaves_the_node_count_unchanged() {
    let (mut store, raw, _) = file_store("r41_twice");
    store.seed().unwrap();
    let count = node_count(&raw);
    store.seed().unwrap();
    assert_eq!(node_count(&raw), count);
}

#[test]
fn an_edit_to_the_seed_survives_reopening_and_seeding() {
    let (mut store, raw, path) = file_store("r41_reopen");
    store.seed().unwrap();
    let prompt = store.require("fairoot").unwrap();
    store.update_content(&prompt, "my own prompt").unwrap();
    drop(store);
    let mut reopened = Store::open(&path, step_clock()).unwrap();
    let before = snapshot(&raw);
    reopened.seed().unwrap();
    assert_eq!(snapshot(&raw), before);
    assert_eq!(reopened.require("fairoot").unwrap().text, "my own prompt");
}
