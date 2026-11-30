//! R-120: tasks.move moves a task up or down among its siblings while the harness is stopped and both clients hear docmem_changed; it is refused while started; a bad direction, a missing node and a missing argument are error replies.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use common::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn edits_while_stopped() {
    let live = live(vec![]).await;
    let (mut a, mut b) = live.connect_pair().await;
    let tasks = task_docmem(&mut a, &["First", "Second"]).await;
    let result = a.ok("tasks.move", json!({ "id": tasks[1], "direction": "up" })).await;
    let order: Vec<String> = live.children("work").into_iter().map(|n| n.id).collect();
    assert_eq!(order, [tasks[1].clone(), tasks[0].clone()]);
    assert_eq!(result["id"], json!(tasks[1]));
    b.event_where("docmem_changed", |e| e["root"] == "work").await;
    live.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn refused_while_started_and_on_bad_arguments() {
    let gate = new_gate();
    let live = live(vec![gated(&gate, &finish_done(), 1, 1), reply(&finish_done(), 1, 1)]).await;
    let mut ws = live.connect().await;
    let tasks = task_docmem(&mut ws, &["First", "Second"]).await;
    live.refused(&mut ws, "tasks.move", json!({ "id": tasks[1], "direction": "sideways" })).await;
    live.refused(&mut ws, "tasks.move", json!({ "id": "nope", "direction": "up" })).await;
    live.refused(&mut ws, "tasks.move", json!({ "id": tasks[1] })).await;
    ws.ok("tasks.start", start_args("work")).await;
    live.until_calls(1).await;
    assert_eq!(live.refused(&mut ws, "tasks.move", json!({ "id": tasks[1], "direction": "up" })).await, "stop the harness before editing tasks by hand");
    gate.notify_one();
    live.shutdown().await;
}
