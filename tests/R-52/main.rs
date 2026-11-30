//! R-52 Runs outlive clients: a client starts a harness run and disconnects while the model call is in flight; the run finishes and the tree shows it.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use common::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_run_finishes_after_its_client_leaves() {
    let gate = new_gate();
    let live = live(vec![gated(&gate, &finish_done(), 1, 1)]).await;
    let mut starter = live.connect().await;
    let tasks = task_docmem(&mut starter, &["Do it"]).await;
    starter.ok("tasks.start", start_args("work")).await;
    live.until_calls(1).await;
    starter.close().await;
    live.until_clients(0).await;
    gate.notify_one();
    let mut watcher = live.connect().await;
    within(async {
        while watcher.ok("tasks.status", json!({})).await["state"] != "stopped" {
            tokio::task::yield_now().await;
        }
    })
    .await;
    let summary = &live.children("work")[0];
    assert_eq!((summary.context_type.as_str(), summary.context_value.as_str()), ("summary", "done"));
    assert_eq!(live.children(&summary.id)[0].id, tasks[0]);
    live.shutdown().await;
}
