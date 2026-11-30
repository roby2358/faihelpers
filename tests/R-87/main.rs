//! R-87: roots.list returns every root by created_at; malformed args are an error reply.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn lists_every_root_by_creation() {
    let live = live(vec![]).await;
    let mut ws = live.connect().await;
    ws.ok("docmem.create", json!({ "id": "b" })).await;
    ws.ok("docmem.create", json!({ "id": "a" })).await;
    let roots = ws.ok("roots.list", json!({})).await;
    let ids: Vec<&str> = roots.as_array().unwrap().iter().map(|r| r["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["root-prompt", "b", "a"]);
    roots.as_array().unwrap().iter().for_each(assert_node_shape);
    live.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn malformed_args_are_refused() {
    let live = live(vec![]).await;
    let mut ws = live.connect().await;
    assert!(live.refused(&mut ws, "roots.list", json!({ "root": "x" })).await.contains("roots.list"));
    live.shutdown().await;
}
