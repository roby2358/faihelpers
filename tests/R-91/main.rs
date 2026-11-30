//! R-91: docmem.serialize returns the serialized text; a missing argument and a missing node are error replies.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn serializes_and_refuses() {
    let live = live(vec![]).await;
    let mut ws = live.connect().await;
    ws.ok("docmem.create", json!({ "id": "d" })).await;
    ws.ok("node.create", note_args("d", "One.")).await;
    ws.ok("node.create", note_args("d", "Two.")).await;
    assert_eq!(ws.ok("docmem.serialize", json!({ "id": "d" })).await, json!("One.\n\nTwo."));
    live.refused(&mut ws, "docmem.serialize", json!({})).await;
    live.refused(&mut ws, "docmem.serialize", json!({ "id": "nope" })).await;
    live.shutdown().await;
}
