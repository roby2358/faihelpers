//! R-50 Harness status wins: the status written when a run ends replaces any status the
//! worker wrote.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;

#[tokio::test]
async fn a_worker_that_marks_itself_done_and_suspends_is_queued() {
    let mut store = memory_store();
    let tree = build_tasks(&mut store, "work", "{status=queued} A");
    let a = tree.id("A");
    let rig = rig(store, vec![]);
    rig.client.push(reply(&fenced(&format!("docmem_update_content(\"{a}\", \"{{status=done}}\\nA\")\nsuspend()")), 1, 1));
    rig.client.push(reply(&fenced("finish(\"a\")"), 1, 1));
    let handle = rig.supervisor.start("work", "test/model", None).unwrap();
    rig.until_calls(2).await;
    handle.await.unwrap();
    let log = rig.log();
    assert!(log.contains(&format!("suspend {a}; queued (failures 0, tokens 1 in 1 out)")), "{log:?}");
}
