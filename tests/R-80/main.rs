//! R-80 Stale-running reset: at start, before selecting, every running task becomes queued
//! with a log line.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;

#[tokio::test]
async fn a_running_task_is_queued_before_selection_and_logged() {
    let mut store = memory_store();
    let tree = build_tasks(&mut store, "work", "{status=running, attempts=1, failures=0} A\nsummary :: summary:task:done\n  {status=running} Hidden");
    let a = tree.id("A");
    let rig = rig(store, vec![reply(&fenced("finish(\"a\")"), 1, 1)]);
    rig.run("work", None).await;
    let log = rig.log();
    assert_eq!(log[0], format!("reset stale running task {a} to queued"));
    assert!(log[1].starts_with(&format!("running {a} (attempt 2,")), "{log:?}");
    assert_eq!(rig.state(&tree.id("Hidden")).get("status"), Some("running"), "nothing beneath a summary is touched");
}
