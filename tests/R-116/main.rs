//! R-116: tasks.stop cancels the run in flight, which ends as aborted, and both clients hear the harness stop; with nothing running it changes nothing; malformed args are an error reply.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use common::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stops_the_harness() {
    let live = live(vec![Step::Hang]).await;
    let (mut a, mut b) = live.connect_pair().await;
    let tasks = task_docmem(&mut a, &["Do it"]).await;
    assert_eq!(a.ok("tasks.stop", json!({})).await, json!(null));
    a.ok("tasks.start", start_args("work")).await;
    live.until_calls(1).await;
    live.refused(&mut a, "tasks.stop", json!({ "now": true })).await;
    assert_eq!(a.ok("tasks.stop", json!({})).await, json!(null));
    b.event_where("harness", |e| e["state"] == "stopped").await;
    let log = a.ok("tasks.log", json!({})).await;
    let lines: Vec<&str> = log.as_array().unwrap().iter().map(|l| l["line"].as_str().unwrap()).collect();
    assert!(lines.contains(&"stop requested"));
    assert!(lines.iter().any(|l| l.starts_with(&format!("aborted {}", tasks[0]))), "{lines:?}");
    live.shutdown().await;
}
