//! R-98: node.update_context replaces the three context fields and both clients hear docmem_changed; a missing argument, a missing node and a readonly node are error replies.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn updates_context() {
    let live = live(vec![]).await;
    let (mut a, mut b) = live.connect_pair().await;
    a.ok("docmem.create", json!({ "id": "d" })).await;
    let n = a.ok("node.create", note_args("d", "body")).await;
    let args = json!({ "id": n["id"], "context_type": "scene", "context_name": "a name longer than twenty-four", "context_value": "1" });
    let updated = a.ok("node.update_context", args).await;
    assert_eq!((updated["context_type"].clone(), updated["text"].clone()), (json!("scene"), json!("body")));
    b.event_where("docmem_changed", |e| e["node"]["context_type"] == "scene").await;
    live.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bad_arguments_and_missing_nodes_are_refused() {
    let live = live(vec![]).await;
    let mut ws = live.connect().await;
    ws.ok("docmem.create", json!({ "id": "d" })).await;
    let n = ws.ok("node.create", note_args("d", "body")).await;
    live.refused(&mut ws, "node.update_context", json!({ "id": n["id"], "context_type": "x", "context_name": "" })).await;
    let missing = json!({ "id": "nope", "context_type": "x", "context_name": "", "context_value": "" });
    live.refused(&mut ws, "node.update_context", missing).await;
    let imported = ws.ok("text.import", json!({ "name": "f.txt", "text": "line", "mode": "lines" })).await;
    let line = ws.ok("tree.get", json!({ "root": imported })).await[1].clone();
    let readonly = json!({ "id": line["id"], "context_type": "x", "context_name": "", "context_value": "" });
    assert!(live.refused(&mut ws, "node.update_context", readonly).await.contains("readonly"));
    live.shutdown().await;
}
