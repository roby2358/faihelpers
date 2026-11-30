//! R-122: tasks.status returns {state, root, current, model, budget, spent}; malformed args are an error reply.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use common::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn reports_the_harness() {
    let gate = new_gate();
    let live = live(vec![gated(&gate, &finish_done(), 30, 12)]).await;
    let mut ws = live.connect().await;
    let stopped = json!({ "state": "stopped", "root": null, "current": null, "model": null, "budget": null, "spent": 0 });
    assert_eq!(ws.ok("tasks.status", json!({})).await, stopped);
    let tasks = task_docmem(&mut ws, &["Do it"]).await;
    ws.ok("tasks.start", json!({ "root": "work", "model": "test/model", "budget": 1000 })).await;
    live.until_calls(1).await;
    let running = json!({ "state": "started", "root": "work", "current": tasks[0], "model": "test/model", "budget": 1000, "spent": 0 });
    assert_eq!(ws.ok("tasks.status", json!({})).await, running);
    gate.notify_one();
    ws.event_where("harness", |e| e["state"] == "stopped").await;
    assert_eq!(ws.ok("tasks.status", json!({})).await["spent"], json!(42));
    live.refused(&mut ws, "tasks.status", json!({ "x": 1 })).await;
    live.shutdown().await;
}
