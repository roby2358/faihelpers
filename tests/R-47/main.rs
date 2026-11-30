//! R-47 Sequential tasks: a harness runs one task at a time.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;

#[tokio::test]
async fn no_two_runs_overlap() {
    let mut store = memory_store();
    build_tasks(&mut store, "work", "{status=queued} A\n{status=queued} B\n{status=queued} C");
    let steps = (0..3).flat_map(|_| [reply(&fenced("hello_world()"), 1, 1), reply(&fenced("finish(\"x\")"), 1, 1)]).collect();
    let rig = rig(store, steps);
    rig.run("work", None).await;
    assert_eq!(rig.client.calls(), 6);
    assert_eq!(rig.client.overlap(), (0, 1));
}
