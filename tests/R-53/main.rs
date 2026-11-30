//! R-53 Nothing starts itself: a server started on a database left mid-run has no run active, and the interrupted task stays marked running until a start resets it.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use common::*;
use serde_json::json;

use faihelpers::{Placement, Store};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_restart_starts_nothing() {
    let (mut store, _raw, path) = file_store("r53");
    let task = {
        build_tasks(&mut store, "work", "");
        store.create_node(Placement::AppendChild, "work", "{status=running, attempts=1}\nInterrupted", &faihelpers::Context::new("task", "", "")).unwrap()
    };
    drop(store);
    let reopened = Store::open(&path, step_clock()).expect("reopen");
    let live = live_on(reopened, vec![reply(&finish_done(), 1, 1)], true).await;
    let mut ws = live.connect().await;
    assert_eq!(ws.ok("tasks.status", json!({})).await["state"], json!("stopped"));
    assert_eq!(ws.ok("chat.status", json!({})).await["working"], json!(false));
    assert_eq!(live.client.calls(), 0);
    assert!(live.find(&task.id).unwrap().text.starts_with("{status=running,"));
    ws.ok("tasks.start", start_args("work")).await;
    ws.event_where("log", |e| e["line"] == format!("reset stale running task {} to queued", task.id).as_str()).await;
    ws.event_where("harness", |e| e["state"] == "stopped").await;
    live.shutdown().await;
}
