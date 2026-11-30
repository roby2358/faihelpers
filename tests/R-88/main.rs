//! R-88: tree.get returns the whole docmem in preorder; a missing argument, a missing root and a non-root are error replies.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn returns_the_docmem_in_preorder() {
    let live = live(vec![]).await;
    let mut ws = live.connect().await;
    ws.ok("docmem.create", json!({ "id": "d" })).await;
    let a = ws.ok("node.create", note_args("d", "A")).await;
    ws.ok("node.create", note_args(a["id"].as_str().unwrap(), "A1")).await;
    ws.ok("node.create", note_args("d", "B")).await;
    let tree = ws.ok("tree.get", json!({ "root": "d" })).await;
    let texts: Vec<&str> = tree.as_array().unwrap().iter().map(|n| n["text"].as_str().unwrap()).collect();
    assert_eq!(texts, ["", "A", "A1", "B"]);
    live.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bad_arguments_and_missing_nodes_are_refused() {
    let live = live(vec![]).await;
    let mut ws = live.connect().await;
    ws.ok("docmem.create", json!({ "id": "d" })).await;
    let a = ws.ok("node.create", note_args("d", "A")).await;
    live.refused(&mut ws, "tree.get", json!({})).await;
    assert_eq!(live.refused(&mut ws, "tree.get", json!({ "root": "nope" })).await, "Node nope not found");
    live.refused(&mut ws, "tree.get", json!({ "root": a["id"] })).await;
    live.shutdown().await;
}
