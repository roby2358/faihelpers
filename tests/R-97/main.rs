//! R-97: node.update_content replaces the text and both clients hear docmem_changed; a missing argument, a missing node, a readonly node and a task node of a started harness are error replies.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use common::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn updates_content() {
    let live = live(vec![]).await;
    let (mut a, mut b) = live.connect_pair().await;
    a.ok("docmem.create", json!({ "id": "d" })).await;
    let n = a.ok("node.create", note_args("d", "old")).await;
    let updated = a.ok("node.update_content", json!({ "id": n["id"], "text": "new text" })).await;
    assert_eq!((updated["text"].clone(), updated["token_count"].clone()), (json!("new text"), json!(2)));
    b.event_where("docmem_changed", |e| e["node"]["text"] == "new text").await;
    live.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bad_arguments_and_missing_nodes_are_refused() {
    let gate = new_gate();
    let live = live(vec![gated(&gate, &finish_done(), 1, 1)]).await;
    let mut ws = live.connect().await;
    ws.ok("docmem.create", json!({ "id": "d" })).await;
    let n = ws.ok("node.create", note_args("d", "old")).await;
    live.refused(&mut ws, "node.update_content", json!({ "id": n["id"] })).await;
    live.refused(&mut ws, "node.update_content", json!({ "id": "nope", "text": "x" })).await;
    let imported = ws.ok("text.import", json!({ "name": "f.txt", "text": "line", "mode": "lines" })).await;
    let line = ws.ok("tree.get", json!({ "root": imported })).await[1].clone();
    assert!(live.refused(&mut ws, "node.update_content", json!({ "id": line["id"], "text": "x" })).await.contains("readonly"));
    let tasks = task_docmem(&mut ws, &["Do it"]).await;
    ws.ok("tasks.start", start_args("work")).await;
    live.until_calls(1).await;
    assert!(live.refused(&mut ws, "node.update_content", json!({ "id": tasks[0], "text": "x" })).await.contains("stop the harness"));
    gate.notify_one();
    live.shutdown().await;
}
