//! R-83 Hand edits to tasks: add task appends under the root in every state; edit,
//! requeue, move and delete are refused while that task docmem's harness is started and
//! allowed otherwise; create task docmem makes a task_list root.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::*;

const REFUSED: &str = "stop the harness before editing tasks by hand";

fn queue() -> (Rig, Tree) {
    let mut store = memory_store();
    let tree = build_tasks(&mut store, "work", "{status=queued} A\n{status=done} B\n{status=failed} C");
    build_tasks(&mut store, "other", "{status=failed} X");
    (rig(store, vec![Step::Hang]), tree)
}

#[tokio::test]
async fn while_started_only_add_task_is_allowed_on_that_docmem() {
    let (rig, tree) = queue();
    let handle = rig.supervisor.start("work", "test/model", None).unwrap();
    rig.until_calls(1).await;
    let added = rig.supervisor.add_task("work", "  Later  ", "voice").unwrap();
    assert_eq!((added.text.as_str(), added.context_name.as_str(), added.parent_id.as_deref()), ("{status=queued}\nLater", "voice", Some("work")));
    assert_eq!(rig.children("work").last().unwrap().id, added.id);
    let b = tree.id("B");
    assert_eq!(rig.supervisor.edit_task(&b, "x").unwrap_err(), REFUSED);
    assert_eq!(rig.supervisor.requeue_task(&b).unwrap_err(), REFUSED);
    assert_eq!(rig.supervisor.move_task(&b, Direction::Up).unwrap_err(), REFUSED);
    assert_eq!(rig.supervisor.delete_task(&b).unwrap_err(), REFUSED);
    let x = rig.children("other")[0].id.clone();
    assert!(rig.supervisor.requeue_task(&x).unwrap().text.starts_with("{status=queued, updated="));
    rig.supervisor.stop();
    handle.await.unwrap();
}

#[test]
fn while_stopped_every_edit_is_allowed() {
    let (rig, tree) = queue();
    let (a, b, c) = (tree.id("A"), tree.id("B"), tree.id("C"));
    assert_eq!(rig.supervisor.edit_task(&a, "{status=queued}\nNew words").unwrap().text, "{status=queued}\nNew words");
    let requeued = rig.supervisor.requeue_task(&c).unwrap();
    assert_eq!(rig.state(&requeued.id).get("status"), Some("queued"));
    rig.supervisor.move_task(&b, Direction::Up).unwrap();
    assert_eq!(child_ids(&rig.memory.lock().unwrap().store, "work"), vec![b.clone(), a.clone(), c.clone()]);
    rig.supervisor.move_task(&b, Direction::Up).unwrap();
    rig.supervisor.move_task(&a, Direction::Down).unwrap();
    assert_eq!(child_ids(&rig.memory.lock().unwrap().store, "work"), vec![b.clone(), c.clone(), a.clone()]);
    rig.supervisor.delete_task(&c).unwrap();
    assert_eq!(child_ids(&rig.memory.lock().unwrap().store, "work"), vec![b, a]);
    let added = rig.supervisor.add_task("work", "More", "").unwrap();
    assert_eq!(added.context_type, "task");
}

#[test]
fn add_task_needs_text_and_a_task_docmem() {
    let (rig, _) = queue();
    assert_eq!(rig.supervisor.add_task("work", "   ", "").unwrap_err(), "task text is empty");
    docmem(&mut rig.memory.lock().unwrap().store, "plain");
    assert_eq!(rig.supervisor.add_task("plain", "x", "").unwrap_err(), "plain is not a task docmem");
}

#[test]
fn the_edits_refuse_a_node_that_is_not_a_task() {
    let (rig, _) = queue();
    assert_eq!(rig.supervisor.edit_task("work", "x").unwrap_err(), "work is not a task");
}

#[test]
fn create_task_docmem_makes_a_task_list_root() {
    let (rig, _) = queue();
    let root = rig.supervisor.create_task_docmem("novel").unwrap();
    assert_eq!((root.context_type.as_str(), root.context_name.as_str(), root.parent_id), ("task_list", "novel", None));
    assert!(!root.context_value.is_empty());
    assert!(rig.supervisor.create_task_docmem("novel").is_err());
}
