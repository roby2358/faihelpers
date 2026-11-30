//! R-126: harness events reach both clients when the harness starts, moves to a task, adds a run's tokens and stops, with state, root, current, budget and spent.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use common::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_run_is_heard_by_both() {
    let live = live(vec![reply(&finish_done(), 5, 2)]).await;
    let (mut a, mut b) = live.connect_pair().await;
    let tasks = task_docmem(&mut a, &["Do it"]).await;
    a.ok("tasks.start", json!({ "root": "work", "model": "test/model", "budget": 100 })).await;
    let event = |state: &str, current: serde_json::Value, spent: u64| {
        json!({ "event": "harness", "state": state, "root": "work", "current": current, "budget": 100, "spent": spent })
    };
    let expected = [
        event("started", json!(null), 0),
        event("started", json!(tasks[0]), 0),
        event("started", json!(tasks[0]), 7),
        event("started", json!(null), 7),
        event("stopped", json!(null), 7),
    ];
    for ws in [&mut a, &mut b] {
        let mut heard = Vec::new();
        while heard.len() < expected.len() {
            heard.push(ws.event("harness").await);
        }
        assert_eq!(heard, expected);
    }
    live.shutdown().await;
}
