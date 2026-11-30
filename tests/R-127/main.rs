//! R-127: log events reach both clients for each line the harness logs, with at and line.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use common::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn harness_lines_are_heard_by_both() {
    let live = live(vec![reply(&finish_done(), 1, 1)]).await;
    let (mut a, mut b) = live.connect_pair().await;
    task_docmem(&mut a, &["Do it"]).await;
    a.ok("tasks.start", start_args("work")).await;
    for ws in [&mut a, &mut b] {
        let last = ws.event_where("log", |e| e["line"] == "no eligible task; stopped").await;
        let keys: Vec<&String> = last.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["event", "at", "line"]);
        assert!(last["at"].as_str().unwrap().ends_with('Z'));
    }
    let log = a.ok("tasks.log", json!({})).await;
    assert_eq!(log.as_array().unwrap().last().unwrap()["line"], "no eligible task; stopped");
    live.shutdown().await;
}
