//! R-81 Start and stop: start is refused without a key, with an empty model or a zero
//! budget, on a docmem that is not a task docmem, and while started; stop abandons the call
//! in flight, the task ends as aborted, and the state turns stopped.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::*;

#[test]
fn start_without_a_key_is_refused() {
    let mut store = memory_store();
    build_tasks(&mut store, "work", "A");
    let rig = rig_with_key(store, vec![], false);
    assert_eq!(rig.supervisor.start("work", "test/model", None).unwrap_err(), "OPENROUTER_API_KEY is not set");
    assert_eq!(rig.supervisor.status().state, HarnessState::Stopped);
}

#[test]
fn start_on_a_docmem_that_is_not_a_task_docmem_is_refused() {
    let mut store = memory_store();
    docmem(&mut store, "notes");
    let rig = rig(store, vec![]);
    assert_eq!(rig.supervisor.start("notes", "test/model", None).unwrap_err(), "notes is not a task docmem");
    assert_eq!(rig.supervisor.start("missing", "test/model", None).unwrap_err(), "missing is not a task docmem");
}

#[test]
fn start_with_an_empty_model_or_a_zero_budget_is_refused() {
    let mut store = memory_store();
    build_tasks(&mut store, "work", "A");
    let rig = rig(store, vec![]);
    assert_eq!(rig.supervisor.start("work", "  ", None).unwrap_err(), "a model is required");
    assert_eq!(rig.supervisor.start("work", "test/model", Some(0)).unwrap_err(), "token budget must be a positive whole number");
}

#[tokio::test]
async fn a_second_start_is_refused_while_started() {
    let mut store = memory_store();
    build_tasks(&mut store, "work", "A");
    let rig = rig(store, vec![Step::Hang]);
    let handle = rig.supervisor.start("work", "test/model", Some(1000)).unwrap();
    rig.until_calls(1).await;
    assert_eq!(rig.supervisor.start("work", "test/model", None).unwrap_err(), "a harness is already running");
    rig.supervisor.stop();
    handle.await.unwrap();
}

#[tokio::test]
async fn stop_during_a_model_call_ends_the_task_as_aborted_and_the_state_stopped() {
    let mut store = memory_store();
    let tree = build_tasks(&mut store, "work", "{status=queued, failures=2} A\n{status=queued} B");
    let a = tree.id("A");
    let rig = rig(store, vec![Step::Hang]);
    let handle = rig.supervisor.start("work", "test/model", Some(1000)).unwrap();
    rig.until_calls(1).await;
    let status = rig.supervisor.status();
    assert_eq!((status.state, status.current.as_deref(), status.budget, status.model.as_deref()), (HarnessState::Started, Some(a.as_str()), Some(1000), Some("test/model")));
    rig.supervisor.stop();
    handle.await.unwrap();
    let state = rig.state(&a);
    assert_eq!((state.get("status"), state.get("failures")), (Some("queued"), Some("2")));
    let log = rig.log();
    assert_eq!(log[log.len() - 2..], [
        "stop requested".to_string(),
        format!("aborted {a}; queued (failures 2, tokens 0 in 0 out)"),
    ]);
    let status = rig.supervisor.status();
    assert_eq!((status.state, status.current), (HarnessState::Stopped, None));
    assert_eq!(rig.state(&tree.id("B")).get("attempts"), None);
}

#[tokio::test]
async fn the_harness_reports_its_start_and_stop() {
    let mut store = memory_store();
    build_tasks(&mut store, "work", "{status=done} A");
    let rig = rig(store, vec![]);
    rig.run("work", None).await;
    let states: Vec<HarnessState> = rig.events.lock().unwrap().iter().filter_map(|e| match e {
        HarnessEvent::Status(status) => Some(status.state),
        _ => None,
    }).collect();
    assert_eq!(states.first(), Some(&HarnessState::Started));
    assert_eq!(states.last(), Some(&HarnessState::Stopped));
}

#[tokio::test]
async fn a_stopped_supervisor_can_start_again() {
    let mut store = memory_store();
    build_tasks(&mut store, "work", "{status=done} A");
    let rig = rig(store, vec![]);
    rig.run("work", None).await;
    rig.run("work", None).await;
    assert_eq!(rig.log(), vec!["no eligible task; stopped", "no eligible task; stopped"]);
}
