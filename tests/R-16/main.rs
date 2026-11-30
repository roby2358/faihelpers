//! R-16 Token estimate: ceil(Unicode characters / CHARS_PER_TOKEN).

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;

use faihelpers::node::{estimate_tokens, CHARS_PER_TOKEN};

#[test]
fn counts_at_the_boundaries() {
    assert_eq!(estimate_tokens(""), 0);
    assert_eq!(estimate_tokens("a"), 1);
    assert_eq!(estimate_tokens(&"a".repeat(CHARS_PER_TOKEN)), 1);
    assert_eq!(estimate_tokens(&"a".repeat(CHARS_PER_TOKEN + 1)), 2);
}

#[test]
fn each_emoji_is_one_character() {
    let emoji = "\u{1F600}".repeat(CHARS_PER_TOKEN + 1);
    assert_eq!(estimate_tokens(&emoji), 2);
}

#[test]
fn stored_nodes_carry_the_estimate() {
    let mut store = memory_store();
    docmem(&mut store, "doc");
    let node = append(&mut store, "doc", &"a".repeat(CHARS_PER_TOKEN + 1));
    assert_eq!(store.require(&node.id).unwrap().token_count, 2);
}
