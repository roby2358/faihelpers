//! R-106: text.import makes a docmem of readonly lines or paragraphs and returns its root id; an unknown mode, an empty text and a missing argument are error replies.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn imports_text() {
    let live = live(vec![]).await;
    let (mut a, mut b) = live.connect_pair().await;
    let root = a.ok("text.import", json!({ "name": "story.txt", "text": "One\ntwo\n\nthree", "mode": "paragraphs" })).await;
    let root = root.as_str().unwrap().to_string();
    assert!(root.starts_with("story."));
    let tree = a.ok("tree.get", json!({ "root": root })).await;
    let pieces: Vec<(String, i64)> =
        tree.as_array().unwrap()[1..].iter().map(|n| (n["text"].as_str().unwrap().to_string(), n["readonly"].as_i64().unwrap())).collect();
    assert_eq!(pieces, [("One\ntwo".to_string(), 1), ("three".to_string(), 1)]);
    b.event("roots_changed").await;
    live.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bad_arguments_are_refused() {
    let live = live(vec![]).await;
    let mut ws = live.connect().await;
    live.refused(&mut ws, "text.import", json!({ "name": "f.txt", "text": "a", "mode": "words" })).await;
    live.refused(&mut ws, "text.import", json!({ "name": "f.txt", "text": "  \n ", "mode": "lines" })).await;
    live.refused(&mut ws, "text.import", json!({ "name": "f.txt", "text": "a" })).await;
    live.shutdown().await;
}
