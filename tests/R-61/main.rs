//! R-61 Suspend and finish: the task router ends the run after the rest of the response;
//! the chat router fails both.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::*;

fn reply(bench: &mut Bench, router: &mut Router, block: &str) -> Reply {
    match bench.respond(router, &fenced(block)) {
        Execution::Replied(reply) => reply,
        other => panic!("expected a reply, got {other:?}"),
    }
}

#[test]
fn suspend_in_a_task_terminates() {
    let result = Bench::new().run(&mut Router::task(), "suspend", &["ignored"]);
    assert!(result.success);
    assert_eq!(result.result, "suspend: run suspended");
    assert_eq!(result.terminate, Some(Terminate::Suspend));
}

#[test]
fn finish_in_a_task_joins_its_arguments_and_trims_outer_newlines() {
    let result = Bench::new().run(&mut Router::task(), "finish", &["\n\nDid the", "work.\n"]);
    assert!(result.success);
    assert_eq!(result.result, "finish: task finished");
    assert_eq!(result.terminate, Some(Terminate::Finish));
    assert_eq!(result.summary.as_deref(), Some("Did the work."));
}

#[test]
fn finish_without_a_summary_fails() {
    let mut bench = Bench::new();
    for args in [&[][..], &[""][..], &["\n\n"][..]] {
        let result = bench.run(&mut Router::task(), "finish", args);
        assert!(!result.success);
        assert_eq!(result.result, "requires a summary");
        assert_eq!(result.terminate, None);
    }
}

#[test]
fn both_fail_in_the_chat_router() {
    let mut bench = Bench::new();
    for (name, args) in [("suspend", &[][..]), ("finish", &["summary"][..])] {
        let result = bench.run(&mut Router::chat(), name, args);
        assert!(!result.success);
        assert_eq!(result.result, "no-op outside a task run");
        assert_eq!(result.terminate, None);
    }
}

#[test]
fn a_chat_terminator_stops_the_rest_of_the_response() {
    let mut bench = Bench::new();
    let reply = reply(&mut bench, &mut Router::chat(), "suspend()\ndocmem_create(\"after\")");
    assert_eq!(reply.text, "error suspend: no-op outside a task run");
    assert!(bench.store.find("after").unwrap().is_none());
}

#[test]
fn a_terminator_takes_effect_after_the_calls_that_follow_it() {
    let mut bench = Bench::new();
    let reply = reply(&mut bench, &mut Router::task(), "finish(\"done\")\ndocmem_create(\"after\")");
    assert_eq!(reply.text, "finish: task finished\n\ndocmem_create: created docmem after");
    assert_eq!(reply.terminate, Some(Terminate::Finish));
    assert_eq!(reply.summary.as_deref(), Some("done"));
    assert!(reply.work_done);
}

#[test]
fn a_terminator_alone_is_not_work_done() {
    let reply = reply(&mut Bench::new(), &mut Router::task(), "suspend()");
    assert_eq!(reply.terminate, Some(Terminate::Suspend));
    assert!(!reply.work_done);
}

#[test]
fn a_second_terminator_replaces_the_first() {
    let mut bench = Bench::new();
    let reply1 = reply(&mut bench, &mut Router::task(), "finish(\"first\")\nsuspend()");
    assert_eq!(reply1.terminate, Some(Terminate::Suspend));
    assert_eq!(reply1.summary, None);
    let reply2 = reply(&mut bench, &mut Router::task(), "suspend()\nfinish(\"second\")");
    assert_eq!(reply2.terminate, Some(Terminate::Finish));
    assert_eq!(reply2.summary.as_deref(), Some("second"));
}

#[test]
fn a_later_failure_cancels_the_terminator_and_marks_the_output() {
    let mut bench = Bench::new();
    let reply = reply(&mut bench, &mut Router::task(), "finish(\"done\")\ndocmem_delete(\"missing\")");
    assert_eq!(reply.text, "finish: task finished\n\nerror docmem_delete: Node missing not found (finish cancelled)");
    assert_eq!(reply.terminate, None);
    assert_eq!(reply.summary, None);
}

#[test]
fn a_failing_terminator_cancels_an_earlier_one() {
    let mut bench = Bench::new();
    let reply = reply(&mut bench, &mut Router::task(), "suspend()\nfinish(\"\")");
    assert_eq!(reply.text, "suspend: run suspended\n\nerror finish: requires a summary (suspend cancelled)");
    assert_eq!(reply.terminate, None);
}
