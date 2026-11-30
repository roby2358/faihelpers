//! R-60 Validate, then execute: parse errors and unknown names run nothing; otherwise
//! calls run in order until one fails, and the outputs form one reply.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::commands::known_commands;
use faihelpers::*;

#[test]
fn a_tool_less_response_is_reported_as_such() {
    let mut bench = Bench::new();
    assert_eq!(bench.respond(&mut Router::chat(), "No tools here."), Execution::ToolLess);
}

#[test]
fn a_parse_error_beside_valid_blocks_runs_nothing() {
    let mut bench = Bench::new();
    let response = format!("{}\n{}\n{}", fenced("docmem_create(\"made\")"), fenced("f(42)"), fenced("g(bare)"));
    let text = reply_text(bench.respond(&mut Router::chat(), &response));
    let errors: Vec<&str> = text.split("\n\n").collect();
    assert_eq!(errors.len(), 2, "{text}");
    assert!(errors.iter().all(|e| e.starts_with("error pytool: parse error: line 1, column ")), "{text}");
    assert!(bench.store.find("made").unwrap().is_none());
}

#[test]
fn an_unknown_name_among_known_ones_runs_nothing() {
    let mut bench = Bench::new();
    let response = fenced("docmem_create(\"made\")\nfrobnicate()\nzap()\nfrobnicate()");
    let text = reply_text(bench.respond(&mut Router::chat(), &response));
    let available: Vec<&str> = known_commands().into_iter().collect();
    assert_eq!(text, format!("error pytool: unknown function(s): frobnicate, zap. Available: {}", available.join(", ")));
    assert!(bench.store.find("made").unwrap().is_none());
}

#[test]
fn the_available_list_is_sorted() {
    let names: Vec<&str> = known_commands().into_iter().collect();
    let mut sorted = names.clone();
    sorted.sort();
    assert_eq!(names, sorted);
}

#[test]
fn a_failing_call_stops_the_ones_after_it() {
    let mut bench = Bench::new();
    let response = fenced("docmem_create(\"one\")\ndocmem_delete(\"missing\")\ndocmem_create(\"three\")");
    let execution = bench.respond(&mut Router::chat(), &response);
    let Execution::Replied(reply) = execution else { panic!("expected a reply, got {execution:?}") };
    assert_eq!(reply.text, "docmem_create: created docmem one\n\nerror docmem_delete: Node missing not found");
    assert!(reply.work_done);
    assert!(bench.store.find("one").unwrap().is_some());
    assert!(bench.store.find("three").unwrap().is_none());
}

#[test]
fn successes_are_joined_by_blank_lines_without_echoing_the_call() {
    let mut bench = Bench::new();
    let text = reply_text(bench.respond(&mut Router::chat(), &fenced("hello_world()\nhello_world()")));
    assert_eq!(text, "hello_world: Hello, World!\n\nhello_world: Hello, World!");
}

#[test]
fn a_cancel_ends_at_once_and_drops_the_outputs() {
    let mut bench = Bench::new();
    let checks = std::cell::Cell::new(0);
    let cancelled = || {
        checks.set(checks.get() + 1);
        checks.get() > 1
    };
    let mut workspace = Workspace { store: &mut bench.store, focus: &mut bench.focus };
    let response = fenced("docmem_create(\"one\")\ndocmem_create(\"two\")");
    let execution = execute_response(&response, &mut Router::chat(), &mut workspace, &cancelled);
    assert_eq!(execution, Execution::Cancelled);
    assert!(bench.store.find("one").unwrap().is_some());
    assert!(bench.store.find("two").unwrap().is_none());
}
