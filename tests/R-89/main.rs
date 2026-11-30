//! R-89: node.get returns the node, or null for an id that names none; a missing argument is an error reply.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn returns_the_node_or_null() {
    let live = live(vec![]).await;
    let mut ws = live.connect().await;
    ws.ok("docmem.create", json!({ "id": "d" })).await;
    let a = ws.ok("node.create", note_args("d", "A")).await;
    let got = ws.ok("node.get", json!({ "id": a["id"] })).await;
    assert_eq!(got, a);
    assert_node_shape(&got);
    assert_eq!(ws.ok("node.get", json!({ "id": "nope" })).await, json!(null));
    live.refused(&mut ws, "node.get", json!({ "node": "d" })).await;
    live.shutdown().await;
}
