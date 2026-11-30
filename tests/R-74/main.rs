//! R-74 Task selection: the first eligible task in preorder (queued or no status; waiting
//! with no child task), nothing beneath a summary, restarting from the root each time; with
//! nothing eligible the harness stops and says so.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::harness::next_task;
use faihelpers::*;

fn next(description: &str) -> Option<String> {
    let mut store = memory_store();
    let tree = build_tasks(&mut store, "work", description);
    let found = next_task(&store, "work").unwrap()?;
    tree.name_of(&found.id)
}

#[test]
fn done_failed_and_running_tasks_are_passed_over() {
    assert_eq!(next("{status=done} A\n{status=failed} B\n{status=running} C\n{status=queued} D").as_deref(), Some("D"));
}

#[test]
fn a_task_with_no_status_or_no_block_is_eligible() {
    assert_eq!(next("{status=done} A\n{attempts=1} B").as_deref(), Some("B"));
    assert_eq!(next("{status=done} A\nC").as_deref(), Some("C"));
}

#[test]
fn preorder_puts_a_queued_child_before_a_later_sibling() {
    assert_eq!(next("{status=waiting} A\n  {status=queued} B\n{status=queued} C").as_deref(), Some("B"));
}

#[test]
fn a_waiting_task_is_eligible_only_without_child_tasks() {
    assert_eq!(next("{status=waiting} A\n  {status=done} B\n{status=queued} C").as_deref(), Some("C"));
    assert_eq!(next("{status=waiting} A\n  a note :: note::\n{status=queued} C").as_deref(), Some("A"));
}

#[test]
fn nothing_beneath_a_summary_is_selected() {
    assert_eq!(next("summary :: summary:task:done\n  {status=queued} A\n{status=queued} B").as_deref(), Some("B"));
}

#[test]
fn nodes_that_are_not_tasks_are_never_selected() {
    assert_eq!(next("{status=queued} a note :: note::"), None);
}

#[tokio::test]
async fn a_task_moved_during_its_run_lets_the_tree_as_it_stands_decide() {
    let mut store = memory_store();
    let tree = build_tasks(&mut store, "work", "{status=queued} A\n{status=queued} B");
    let (a, b) = (tree.id("A"), tree.id("B"));
    let rig = rig(store, vec![
        reply(&fenced(&format!("docmem_move_node(\"after\", \"{a}\", \"{b}\")\nsuspend()")), 1, 1),
        reply(&fenced("finish(\"b\")"), 1, 1),
        reply(&fenced("finish(\"a\")"), 1, 1),
    ]);
    rig.run("work", None).await;
    let running: Vec<String> = rig.log().into_iter().filter(|l| l.starts_with("running ")).collect();
    assert!(running[1].starts_with(&format!("running {b} ")), "{running:?}");
    assert!(running[2].starts_with(&format!("running {a} ")), "{running:?}");
}

#[tokio::test]
async fn nothing_eligible_stops_the_harness_and_says_so() {
    let mut store = memory_store();
    build_tasks(&mut store, "work", "{status=done} A");
    let rig = rig(store, vec![]);
    rig.run("work", None).await;
    assert_eq!(rig.log(), vec!["no eligible task; stopped"]);
    assert_eq!(rig.supervisor.status().state, HarnessState::Stopped);
}
