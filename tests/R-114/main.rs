//! R-114: tasks.create makes a task docmem root and both clients hear roots_changed; a taken id and a missing argument are error replies.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn creates_a_task_docmem() {
    let live = live(vec![]).await;
    let (mut a, mut b) = live.connect_pair().await;
    let root = a.ok("tasks.create", json!({ "id": "work" })).await;
    assert_node_shape(&root);
    assert_eq!((root["context_type"].clone(), root["context_name"].clone()), (json!("task_list"), json!("work")));
    b.event("roots_changed").await;
    live.refused(&mut a, "tasks.create", json!({ "id": "work" })).await;
    live.refused(&mut a, "tasks.create", json!({})).await;
    live.shutdown().await;
}
