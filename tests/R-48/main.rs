//! R-48 One harness run: at most one harness is started in the process, whatever the
//! number of task docmems.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::*;

#[tokio::test]
async fn a_start_on_another_docmem_is_refused_and_the_first_is_unaffected() {
    let mut store = memory_store();
    let first = build_tasks(&mut store, "first", "{status=queued} A");
    build_tasks(&mut store, "second", "{status=queued} X");
    let rig = rig(store, vec![Step::Hang]);
    let handle = rig.supervisor.start("first", "test/model", None).unwrap();
    rig.until_calls(1).await;
    let before = rig.supervisor.status();
    assert_eq!(rig.supervisor.start("second", "test/model", None).unwrap_err(), "a harness is already running");
    assert_eq!(rig.supervisor.status(), before);
    assert_eq!((before.state, before.root.as_deref(), before.current), (HarnessState::Started, Some("first"), Some(first.id("A"))));
    rig.supervisor.stop();
    handle.await.unwrap();
    assert_eq!(rig.client.calls(), 1);
}
