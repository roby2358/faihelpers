//! R-133 One chat run: a chat send during a harness run runs alongside it; a second chat send during a chat run is an error reply.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use common::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn chat_beside_the_harness_and_one_at_a_time() {
    let harness_gate = new_gate();
    let chat_gate = new_gate();
    let live = live(vec![gated(&harness_gate, &finish_done(), 1, 1), gated(&chat_gate, "hello", 1, 1)]).await;
    let mut ws = live.connect().await;
    task_docmem(&mut ws, &["Do it"]).await;
    ws.ok("tasks.start", start_args("work")).await;
    live.until_calls(1).await;
    ws.ok("chat.start", json!({ "model": "test/model" })).await;
    ws.ok("chat.send", json!({ "text": "hi" })).await;
    live.until_calls(2).await;
    assert_eq!(live.client.overlap().0, 2, "both model calls are in flight");
    assert_eq!(ws.ok("tasks.status", json!({})).await["state"], json!("started"));
    assert_eq!(ws.ok("chat.status", json!({})).await["working"], json!(true));
    assert_eq!(live.refused(&mut ws, "chat.send", json!({ "text": "again" })).await, "a chat run is active");
    chat_gate.notify_one();
    ws.event_where("chat_status", |e| e["working"] == false).await;
    harness_gate.notify_one();
    ws.event_where("harness", |e| e["state"] == "stopped").await;
    live.shutdown().await;
}
