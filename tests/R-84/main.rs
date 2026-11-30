//! R-84 Chat run: start, send, send while working, an empty send, continue, and a new start that replaces the chat.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use common::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_chat_session() {
    let gate = new_gate();
    let live = live(vec![gated(&gate, "first answer", 1, 1), reply("second answer", 1, 1)]).await;
    let mut ws = live.connect().await;
    ws.ok("chat.start", json!({ "model": "test/model" })).await;
    let long = "x".repeat(100);
    ws.ok("chat.send", json!({ "text": long })).await;
    live.until_calls(1).await;
    assert_eq!(ws.err("chat.send", json!({ "text": "again" })).await, "a chat run is active");
    assert_eq!(ws.err("chat.send", json!({ "text": "" })).await, "the message is empty");
    assert_eq!(live.find("chat_session").unwrap().text, format!("{}...", "x".repeat(77)));
    gate.notify_one();
    ws.event_where("chat_status", |e| e["working"] == false).await;
    ws.ok("chat.continue", json!({})).await;
    ws.event_where("chat_status", |e| e["working"] == false).await;
    let roles: Vec<String> = live.children("chat_session").into_iter().map(|n| format!("{}:{}", n.context_value, n.text)).collect();
    assert_eq!(roles, [format!("user:{long}"), "assistant:first answer".to_string(), "user:Please continue.".to_string(), "assistant:second answer".to_string()]);
    ws.ok("chat.start", json!({ "model": "test/model" })).await;
    assert_eq!(ws.ok("chat.transcript", json!({})).await, json!([]));
    live.shutdown().await;
}
