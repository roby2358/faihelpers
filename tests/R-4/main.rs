//! R-4 Hash formula: Base64 SHA-512 of parent_id|context_type|context_name|context_value|text|order_value.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::*;

use faihelpers::node::node_hash;

// Expected values computed outside Rust:
// printf '%s' 'p1|note|a|b|hello|1' | openssl dgst -sha512 -binary | base64 -w0
const CHILD_HASH: &str =
    "reX5eotAQYcMBO8hyPTtx5AQgjXFh+rKlikFpPsy35S68jnIyp48noaWie9CbqvUtuJEk2DOpXVBkcsZ0zkfuA==";
// printf '%s' '|root|purpose|document||0' | openssl dgst -sha512 -binary | base64 -w0
const ROOT_HASH: &str =
    "iGu6/PE+yLVgEMn/DJxx6A1MulnbiASrjLZ405B+A9xMs2jd27YTI1jwVt8ErRkVsj3Zq5Z2PCuoioWYDNWwxA==";

#[test]
fn hash_matches_the_pipe_joined_fields() {
    assert_eq!(node_hash(Some("p1"), &Context::new("note", "a", "b"), "hello", 1.0), CHILD_HASH);
}

#[test]
fn a_stored_root_hashes_null_parent_as_empty() {
    let mut store = memory_store();
    let root = docmem(&mut store, "doc");
    assert_eq!(root.hash, ROOT_HASH);
    assert_eq!(store.require("doc").unwrap().hash, ROOT_HASH);
}

#[test]
fn each_hashed_field_changes_the_hash() {
    let base = node_hash(Some("p1"), &Context::new("note", "a", "b"), "hello", 1.0);
    let variants = [
        node_hash(Some("p2"), &Context::new("note", "a", "b"), "hello", 1.0),
        node_hash(None, &Context::new("note", "a", "b"), "hello", 1.0),
        node_hash(Some("p1"), &Context::new("task", "a", "b"), "hello", 1.0),
        node_hash(Some("p1"), &Context::new("note", "z", "b"), "hello", 1.0),
        node_hash(Some("p1"), &Context::new("note", "a", "z"), "hello", 1.0),
        node_hash(Some("p1"), &Context::new("note", "a", "b"), "hellp", 1.0),
        node_hash(Some("p1"), &Context::new("note", "a", "b"), "hello", 1.2),
    ];
    for v in variants {
        assert_ne!(v, base);
    }
}

#[test]
fn readonly_and_timestamps_are_not_hashed() {
    let mut store = memory_store();
    docmem(&mut store, "doc");
    let node = append(&mut store, "doc", "text");
    let mut altered = node.clone();
    altered.readonly = true;
    altered.updated_at = "2030-01-01T00:00:00.000Z".to_string();
    altered.created_at = "2030-01-01T00:00:00.000Z".to_string();
    assert_eq!(altered.compute_hash(), node.hash);
}

#[test]
fn updates_recompute_the_stored_hash() {
    let mut store = memory_store();
    docmem(&mut store, "doc");
    let node = append(&mut store, "doc", "text");
    let after_text = store.update_content(&node, "new text").unwrap();
    let after_context = store.update_context(&after_text, &Context::new("task", "x", "y")).unwrap();
    let stored = store.require(&node.id).unwrap();
    assert_eq!(stored.hash, stored.compute_hash());
    assert_eq!(stored.hash, after_context.hash);
    assert_ne!(after_text.hash, node.hash);
    assert_ne!(after_context.hash, after_text.hash);
}
