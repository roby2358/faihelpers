//! R-130: retry_wait events reach both clients when a model call is about to wait before retrying, with source, message and delay_ms.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use common::*;
use serde_json::json;

use std::time::Duration;

use faihelpers::model::{ModelError, SERVICE_RETRYABLE};

/// Plays the client's retry notice, as the OpenRouter client does before a wait.
fn notify_retry(live: &Live, client: usize) {
    let notice = live.notices.lock().unwrap()[client].clone();
    notice(&ModelError::api("HTTP 503: Service Unavailable", SERVICE_RETRYABLE), Duration::from_secs(5));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn harness_and_chat_waits_are_heard_by_both() {
    let harness_gate = new_gate();
    let chat_gate = new_gate();
    let live = live(vec![gated(&harness_gate, &finish_done(), 1, 1), gated(&chat_gate, "hi", 1, 1)]).await;
    let (mut a, mut b) = live.connect_pair().await;
    task_docmem(&mut a, &["Do it"]).await;
    a.ok("tasks.start", start_args("work")).await;
    live.until_calls(1).await;
    a.ok("chat.start", json!({ "model": "test/model" })).await;
    a.ok("chat.send", json!({ "text": "hello" })).await;
    live.until_calls(2).await;
    notify_retry(&live, 0);
    notify_retry(&live, 1);
    let message = "API Error: HTTP 503: Service Unavailable; retrying in 5s";
    for ws in [&mut a, &mut b] {
        for source in ["harness", "chat"] {
            let wait = ws.event_where("retry_wait", |e| e["source"] == source).await;
            assert_eq!(wait, json!({ "event": "retry_wait", "source": source, "message": message, "delay_ms": 5000 }));
        }
    }
    harness_gate.notify_one();
    chat_gate.notify_one();
    live.shutdown().await;
}
