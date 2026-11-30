//! R-90: docmem.expand returns {nodes, total}; a missing or malformed budget and a missing node are error replies.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn expands_to_the_budget() {
    let live = live(vec![]).await;
    let mut ws = live.connect().await;
    ws.ok("docmem.create", json!({ "id": "d" })).await;
    ws.ok("node.create", note_args("d", "first note")).await;
    ws.ok("node.create", note_args("d", "second note")).await;
    let all = ws.ok("docmem.expand", json!({ "id": "d", "max_tokens": 1000 })).await;
    assert_eq!((all["nodes"].as_array().unwrap().len(), all["total"].clone()), (3, json!(3)));
    let cut = ws.ok("docmem.expand", json!({ "id": "d", "max_tokens": 3 })).await;
    let texts: Vec<&str> = cut["nodes"].as_array().unwrap().iter().map(|n| n["text"].as_str().unwrap()).collect();
    assert_eq!((texts, cut["total"].clone()), (vec!["", "second note"], json!(3)));
    live.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bad_arguments_and_missing_nodes_are_refused() {
    let live = live(vec![]).await;
    let mut ws = live.connect().await;
    ws.ok("docmem.create", json!({ "id": "d" })).await;
    live.refused(&mut ws, "docmem.expand", json!({ "id": "d" })).await;
    live.refused(&mut ws, "docmem.expand", json!({ "id": "d", "max_tokens": "many" })).await;
    live.refused(&mut ws, "docmem.expand", json!({ "id": "nope", "max_tokens": 10 })).await;
    live.shutdown().await;
}
