//! R-99: node.delete deletes the node and its subtree and both clients hear docmem_changed with no node; a missing argument and a missing node are error replies.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn deletes_a_subtree() {
    let live = live(vec![]).await;
    let (mut a, mut b) = live.connect_pair().await;
    a.ok("docmem.create", json!({ "id": "d" })).await;
    let n = a.ok("node.create", note_args("d", "parent")).await;
    let child = a.ok("node.create", note_args(n["id"].as_str().unwrap(), "child")).await;
    assert_eq!(a.ok("node.delete", json!({ "id": n["id"] })).await, json!(null));
    assert!(live.find(child["id"].as_str().unwrap()).is_none());
    b.event_where("docmem_changed", |e| e["root"] == "d" && e["node"].is_null()).await;
    live.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bad_arguments_and_missing_nodes_are_refused() {
    let live = live(vec![]).await;
    let mut ws = live.connect().await;
    live.refused(&mut ws, "node.delete", json!({})).await;
    live.refused(&mut ws, "node.delete", json!({ "id": "nope" })).await;
    live.shutdown().await;
}
