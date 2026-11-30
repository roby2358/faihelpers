//! R-117: tasks.add appends a queued task under the task root, while the harness runs too, and both clients hear docmem_changed; a non-task root and a missing argument are error replies.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use common::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn adds_tasks() {
    let gate = new_gate();
    let live = live(vec![gated(&gate, &finish_done(), 1, 1), reply(&finish_done(), 1, 1)]).await;
    let (mut a, mut b) = live.connect_pair().await;
    task_docmem(&mut a, &["First"]).await;
    a.ok("tasks.start", start_args("work")).await;
    live.until_calls(1).await;
    let task = a.ok("tasks.add", json!({ "root": "work", "text": " Second ", "lens": "lens-doc" })).await;
    assert_eq!((task["text"].clone(), task["context_type"].clone(), task["context_name"].clone()), (json!("{status=queued}\nSecond"), json!("task"), json!("lens-doc")));
    b.event_where("docmem_changed", |e| e["node"]["id"] == task["id"]).await;
    gate.notify_one();
    b.event_where("harness", |e| e["state"] == "stopped").await;
    assert_eq!(live.client.calls(), 2);
    live.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bad_arguments_are_refused() {
    let live = live(vec![]).await;
    let mut ws = live.connect().await;
    ws.ok("docmem.create", json!({ "id": "plain" })).await;
    assert_eq!(live.refused(&mut ws, "tasks.add", json!({ "root": "plain", "text": "x", "lens": "" })).await, "plain is not a task docmem");
    live.refused(&mut ws, "tasks.add", json!({ "root": "plain", "text": "x" })).await;
    live.shutdown().await;
}
