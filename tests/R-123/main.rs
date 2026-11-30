//! R-123: tasks.log returns the recent log lines, each {at, line}, oldest first; malformed args are an error reply.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use common::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn returns_the_log() {
    let live = live(vec![reply(&finish_done(), 1, 1)]).await;
    let mut ws = live.connect().await;
    assert_eq!(ws.ok("tasks.log", json!({})).await, json!([]));
    let tasks = task_docmem(&mut ws, &["Do it"]).await;
    ws.ok("tasks.start", start_args("work")).await;
    ws.event_where("harness", |e| e["state"] == "stopped").await;
    let log = ws.ok("tasks.log", json!({})).await;
    let entries = log.as_array().unwrap();
    assert!(entries.iter().all(|e| e.as_object().unwrap().keys().collect::<Vec<_>>() == ["at", "line"]));
    assert!(entries[0]["line"].as_str().unwrap().starts_with(&format!("running {}", tasks[0])));
    assert_eq!(entries.last().unwrap()["line"], "no eligible task; stopped");
    live.refused(&mut ws, "tasks.log", json!({ "x": 1 })).await;
    live.shutdown().await;
}
