//! R-95: docmem.delete deletes the docmem and both clients hear roots_changed and docmem_changed with no node; a missing root, a non-root, a missing argument and the task docmem of a started harness are error replies.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use common::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn deletes_a_docmem() {
    let live = live(vec![]).await;
    let (mut a, mut b) = live.connect_pair().await;
    a.ok("docmem.create", json!({ "id": "d" })).await;
    a.ok("node.create", note_args("d", "A")).await;
    assert_eq!(a.ok("docmem.delete", json!({ "id": "d" })).await, json!(null));
    assert!(live.find("d").is_none());
    b.event_where("docmem_changed", |e| e["root"] == "d" && e["node"].is_null()).await;
    b.event("roots_changed").await;
    live.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bad_arguments_and_missing_nodes_are_refused() {
    let gate = new_gate();
    let live = live(vec![gated(&gate, &finish_done(), 1, 1)]).await;
    let mut ws = live.connect().await;
    ws.ok("docmem.create", json!({ "id": "d" })).await;
    let a = ws.ok("node.create", note_args("d", "A")).await;
    live.refused(&mut ws, "docmem.delete", json!({})).await;
    live.refused(&mut ws, "docmem.delete", json!({ "id": "nope" })).await;
    assert!(live.refused(&mut ws, "docmem.delete", json!({ "id": a["id"] })).await.contains("is not a root"));
    task_docmem(&mut ws, &["Do it"]).await;
    ws.ok("tasks.start", start_args("work")).await;
    live.until_calls(1).await;
    assert!(live.refused(&mut ws, "docmem.delete", json!({ "id": "work" })).await.contains("stop the harness"));
    gate.notify_one();
    live.shutdown().await;
}
