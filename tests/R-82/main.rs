//! R-82 Token ledger and session budget: usage reaches the task's token keys and the
//! session's spent; the budget ends a run before its next model call, a crossing finish
//! still finishes, and no task starts once the budget is spent.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::*;

#[tokio::test]
async fn a_budget_that_ends_mid_run_leaves_the_task_queued_uncharged_and_stops() {
    let mut store = memory_store();
    let tree = build_tasks(&mut store, "work", "{status=queued, failures=1} A\n{status=queued} B");
    let a = tree.id("A");
    let rig = rig(store, vec![reply(&fenced("hello_world()"), 60, 60)]);
    rig.run("work", Some(100)).await;
    assert_eq!(rig.client.calls(), 1);
    let state = rig.state(&a);
    assert_eq!(ledger(&state)[..3], ledger(&StateBlock::from_pairs(&[("status", "queued"), ("attempts", "1"), ("failures", "1")]))[..3]);
    assert_eq!((state.get("tokens_in"), state.get("tokens_out")), (Some("60"), Some("60")));
    assert_eq!(rig.supervisor.status().spent, 120);
    let log = rig.log();
    assert_eq!(log[log.len() - 2..], [format!("budget {a}; queued (failures 1, tokens 60 in 60 out)"), "token budget reached; stopped".to_string()]);
    assert_eq!(rig.state(&tree.id("B")).get("attempts"), None);
}

#[tokio::test]
async fn a_finish_in_the_reply_that_crosses_the_line_still_finishes_and_no_task_starts_after() {
    let mut store = memory_store();
    let tree = build_tasks(&mut store, "work", "{status=queued} A\n{status=queued} B");
    let rig = rig(store, vec![reply(&fenced("hello_world()\nfinish(\"a\")"), 70, 30)]);
    rig.run("work", Some(100)).await;
    assert_eq!(rig.state(&tree.id("A")).get("status"), Some("done"));
    assert_eq!(rig.state(&tree.id("B")).get("attempts"), None);
    assert_eq!(rig.log().last().unwrap(), "token budget reached; stopped");
}

#[tokio::test]
async fn token_keys_and_spent_add_up_over_tasks_and_runs() {
    let mut store = memory_store();
    let tree = build_tasks(&mut store, "work", "{status=queued, tokens_in=5, tokens_out=6} A\n{status=queued} B");
    let rig = rig(store, vec![
        reply(&fenced("hello_world()"), 10, 1),
        reply(&fenced("finish(\"a\")"), 20, 2),
        reply(&fenced("finish(\"b\")"), 30, 3),
    ]);
    rig.run("work", Some(1000)).await;
    let a = rig.state(&tree.id("A"));
    let b = rig.state(&tree.id("B"));
    assert_eq!((a.get("tokens_in"), a.get("tokens_out")), (Some("35"), Some("9")));
    assert_eq!((b.get("tokens_in"), b.get("tokens_out")), (Some("30"), Some("3")));
    assert_eq!(rig.supervisor.status().spent, 66);
}

#[tokio::test]
async fn each_run_is_limited_to_what_the_session_has_left() {
    let mut store = memory_store();
    let tree = build_tasks(&mut store, "work", "{status=queued} A\n{status=queued} B");
    let rig = rig(store, vec![
        reply(&fenced("finish(\"a\")"), 50, 10),
        reply(&fenced("hello_world()"), 30, 10),
    ]);
    rig.run("work", Some(100)).await;
    assert_eq!(rig.state(&tree.id("B")).get("status"), Some("queued"));
    assert_eq!(rig.client.calls(), 2, "the second run stopped once it had spent the 40 left");
}
