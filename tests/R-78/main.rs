//! R-78 Termination table: each outcome's counters, status, fold and harness behaviour,
//! failures reaching the retry limit by each route, a per-task retry_limit, and a task
//! that vanished during its run.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::agent_loop::RunError;
use faihelpers::model::{ModelError, REQUEST, SERVICE_RETRYABLE};
use faihelpers::task_state::{apply_termination, Fold};
use faihelpers::*;

fn run(has_child_tasks: bool, outcome: Outcome, entries: &[(&str, &str)]) -> (String, Option<Fold>) {
    let mut state = StateBlock::from_pairs(entries);
    let fold = apply_termination(&mut state, has_child_tasks, &outcome).unwrap();
    (state.format(), fold)
}

const FRESH: &[(&str, &str)] = &[("status", "running"), ("attempts", "1"), ("failures", "0")];
const AT_TWO: &[(&str, &str)] = &[("status", "running"), ("attempts", "3"), ("failures", "2")];

fn fold(value: &'static str, text: &str) -> Option<Fold> {
    Some(Fold { value, text: text.to_string() })
}

fn error(message: &str) -> Outcome {
    Outcome::Error { message: message.to_string() }
}

#[test]
fn finish_resets_failures_marks_done_and_folds_with_the_summary() {
    let finish = Outcome::Finish { summary: "All good".to_string() };
    assert_eq!(run(false, finish, AT_TWO), ("{status=done, attempts=3, failures=0}".to_string(), fold("done", "All good")));
}

#[test]
fn suspend_after_work_resets_failures_and_rests_by_children() {
    assert_eq!(run(false, Outcome::Suspend { work_done: true }, AT_TWO), ("{status=queued, attempts=3, failures=0}".to_string(), None));
    assert_eq!(run(true, Outcome::Suspend { work_done: true }, FRESH), ("{status=waiting, attempts=1, failures=0}".to_string(), None));
}

#[test]
fn a_bare_suspend_adds_a_failure_and_rests_by_children() {
    assert_eq!(run(false, Outcome::Suspend { work_done: false }, FRESH), ("{status=queued, attempts=1, failures=1}".to_string(), None));
    assert_eq!(run(true, Outcome::Suspend { work_done: false }, FRESH), ("{status=waiting, attempts=1, failures=1}".to_string(), None));
}

#[test]
fn no_commands_adds_a_failure_and_rests_by_children() {
    assert_eq!(run(true, Outcome::NoCommands, FRESH), ("{status=waiting, attempts=1, failures=1}".to_string(), None));
    assert_eq!(run(false, Outcome::NoCommands, FRESH), ("{status=queued, attempts=1, failures=1}".to_string(), None));
}

#[test]
fn error_and_depth_limit_add_a_failure_and_queue_even_with_child_tasks() {
    assert_eq!(run(true, error("boom"), FRESH), ("{status=queued, attempts=1, failures=1}".to_string(), None));
    assert_eq!(run(true, Outcome::DepthLimit, FRESH), ("{status=queued, attempts=1, failures=1}".to_string(), None));
}

#[test]
fn the_uncharged_outcomes_leave_counters_and_queue_even_with_child_tasks() {
    let service = Outcome::ServiceError { message: "API Error: 503".to_string() };
    for outcome in [Outcome::Aborted, service, Outcome::Budget] {
        assert_eq!(run(true, outcome, AT_TWO), ("{status=queued, attempts=3, failures=2}".to_string(), None));
    }
}

#[test]
fn reaching_the_retry_limit_fails_the_task_with_each_routes_reason() {
    let failed = "{status=failed, attempts=3, failures=3}".to_string();
    assert_eq!(run(false, Outcome::NoCommands, AT_TWO), (failed.clone(), fold("failed", "no progress")));
    assert_eq!(run(false, Outcome::Suspend { work_done: false }, AT_TWO), (failed.clone(), fold("failed", "no progress")));
    assert_eq!(run(false, error("API Error: 500"), AT_TWO), (failed.clone(), fold("failed", "API Error: 500")));
    assert_eq!(run(false, Outcome::DepthLimit, AT_TWO), (failed, fold("failed", "depth limit reached")));
}

#[test]
fn a_per_task_retry_limit_is_honoured() {
    let entries = &[("status", "running"), ("failures", "0"), ("retry_limit", "1")];
    assert_eq!(run(false, error("x"), entries), ("{status=failed, failures=1, retry_limit=1}".to_string(), fold("failed", "x")));
}

#[test]
fn service_error_and_budget_stop_the_harness_and_aborted_stops_without_a_line() {
    let service = Outcome::ServiceError { message: "API Error: 503".to_string() };
    assert_eq!(service.halt_line().unwrap(), "API unavailable (API Error: 503); stopped, tasks left queued");
    assert_eq!(Outcome::Budget.halt_line().unwrap(), "token budget reached; stopped");
    assert_eq!(Outcome::Aborted.halt_line(), None);
    assert!(!service.continues() && !Outcome::Budget.continues() && !Outcome::Aborted.continues());
    assert!(Outcome::NoCommands.continues() && error("x").continues() && Outcome::DepthLimit.continues());
}

#[test]
fn a_cancel_is_aborted_a_service_failure_is_service_error_and_the_rest_charge_the_task() {
    assert_eq!(Outcome::of_error(&RunError::Cancelled), Outcome::Aborted);
    let service = RunError::Model(ModelError::api("429", SERVICE_RETRYABLE));
    assert_eq!(Outcome::of_error(&service), Outcome::ServiceError { message: "API Error: 429".to_string() });
    assert_eq!(Outcome::of_error(&RunError::Model(ModelError::api("400", REQUEST))), error("API Error: 400"));
    assert_eq!(Outcome::of_error(&RunError::Model(ModelError::invalid("Empty"))), error("API Error: Empty"));
}

#[tokio::test]
async fn a_service_failure_leaves_the_task_queued_with_failures_unchanged_and_stops_the_harness() {
    let mut store = memory_store();
    let tree = build_tasks(&mut store, "work", "{status=queued, failures=1} A\n{status=queued} B");
    let rig = rig(store, vec![Step::Fail(ModelError::api("503", SERVICE_RETRYABLE))]);
    rig.run("work", None).await;
    let a = rig.state(&tree.id("A"));
    assert_eq!((a.get("status"), a.get("failures"), a.get("attempts")), (Some("queued"), Some("1"), Some("1")));
    assert_eq!(rig.state(&tree.id("B")).get("attempts"), None, "B never ran");
    assert_eq!(rig.log().last().unwrap(), "API unavailable (API Error: 503); stopped, tasks left queued");
    assert_eq!(rig.supervisor.status().state, HarnessState::Stopped);
}

#[tokio::test]
async fn a_request_failure_is_charged_and_the_harness_continues() {
    let mut store = memory_store();
    let tree = build_tasks(&mut store, "work", "{status=queued} A\n{status=queued} B");
    let rig = rig(store, vec![Step::Fail(ModelError::api("400", REQUEST)), reply(&fenced("finish(\"a\")"), 1, 1), reply(&fenced("finish(\"b\")"), 1, 1)]);
    rig.run("work", None).await;
    let log = rig.log();
    let error_line = format!("error {}; queued (failures 1, tokens 0 in 0 out): API Error: 400", tree.id("A"));
    assert!(log.contains(&error_line), "{log:?}");
    assert_eq!(log.last().unwrap(), "no eligible task; stopped");
}

#[tokio::test]
async fn an_unreadable_counter_logs_a_harness_error_and_stops() {
    let mut store = memory_store();
    build_tasks(&mut store, "work", "{status=queued, attempts=lots} A");
    let rig = rig(store, vec![]);
    rig.run("work", None).await;
    let log = rig.log();
    assert_eq!(log, vec!["harness error: state block key attempts is not a whole number: lots".to_string()]);
    assert_eq!(rig.supervisor.status().state, HarnessState::Stopped);
}

#[tokio::test]
async fn a_retry_wait_is_logged_with_its_notice_and_reported() {
    let mut store = memory_store();
    build_tasks(&mut store, "work", "{status=queued} A");
    let rig = rig(store, vec![reply(&fenced("finish(\"a\")"), 1, 1)]);
    rig.run("work", None).await;
    let notice = rig.notices.lock().unwrap()[0].clone();
    notice(&ModelError::api("503", SERVICE_RETRYABLE), std::time::Duration::from_secs(5));
    assert_eq!(rig.log().last().unwrap(), "API Error: 503; retrying in 5s");
    let events = rig.events.lock().unwrap();
    assert!(events.iter().any(|e| matches!(e, HarnessEvent::RetryWait { message, .. } if message == "API Error: 503; retrying in 5s")));
}

#[tokio::test]
async fn a_task_that_vanished_during_its_run_is_logged_and_skipped() {
    let mut store = memory_store();
    let tree = build_tasks(&mut store, "work", "{status=queued} A\n{status=queued} B");
    let a = tree.id("A");
    let rig = rig(store, vec![reply(&fenced(&format!("docmem_delete(\"{a}\")\nsuspend()")), 1, 1), reply(&fenced("finish(\"b\")"), 1, 1)]);
    rig.run("work", None).await;
    let log = rig.log();
    assert!(log.contains(&format!("task {a} vanished during its run")), "{log:?}");
    assert_eq!(rig.state(&tree.id("B")).get("status"), Some("done"));
}
