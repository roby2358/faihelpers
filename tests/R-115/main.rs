//! R-115: tasks.start starts the harness and both clients hear it start; no key, a non-task docmem, a missing root, a missing or non-positive budget and a second start are error replies.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use common::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn starts_the_harness() {
    let gate = new_gate();
    let live = live(vec![gated(&gate, &finish_done(), 1, 1)]).await;
    let (mut a, mut b) = live.connect_pair().await;
    task_docmem(&mut a, &["Do it"]).await;
    assert_eq!(a.ok("tasks.start", json!({ "root": "work", "model": "test/model", "budget": 500 })).await, json!(null));
    let started = b.event_where("harness", |e| e["state"] == "started").await;
    assert_eq!((started["root"].clone(), started["budget"].clone()), (json!("work"), json!(500)));
    live.until_calls(1).await;
    assert_eq!(live.refused(&mut a, "tasks.start", start_args("work")).await, "a harness is already running");
    gate.notify_one();
    b.event_where("harness", |e| e["state"] == "stopped").await;
    live.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bad_arguments_are_refused() {
    let live = live(vec![]).await;
    let mut ws = live.connect().await;
    task_docmem(&mut ws, &["Do it"]).await;
    ws.ok("docmem.create", json!({ "id": "plain" })).await;
    assert_eq!(live.refused(&mut ws, "tasks.start", start_args("plain")).await, "plain is not a task docmem");
    live.refused(&mut ws, "tasks.start", start_args("nope")).await;
    live.refused(&mut ws, "tasks.start", json!({ "root": "work", "model": "test/model" })).await;
    live.refused(&mut ws, "tasks.start", json!({ "root": "work", "model": "test/model", "budget": 0 })).await;
    live.refused(&mut ws, "tasks.start", json!({ "root": "work", "model": "test/model", "budget": -5 })).await;
    live.shutdown().await;
    let keyless = live_on(memory_store(), vec![], false).await;
    let mut ws = keyless.connect().await;
    task_docmem(&mut ws, &["Do it"]).await;
    assert_eq!(keyless.refused(&mut ws, "tasks.start", start_args("work")).await, "OPENROUTER_API_KEY is not set");
    keyless.shutdown().await;
}
