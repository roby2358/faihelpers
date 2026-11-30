//! R-110: chat.send replies when the run is accepted and the run records its turns; an empty message, no started chat and a missing argument are error replies.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use common::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn sends_and_runs() {
    let live = live(vec![reply("hello there", 1, 1)]).await;
    let (mut a, mut b) = live.connect_pair().await;
    a.ok("chat.start", json!({ "model": "test/model" })).await;
    assert_eq!(a.ok("chat.send", json!({ "text": "  hi  " })).await, json!(null));
    b.event_where("chat_turn", |e| e["role"] == "user" && e["text"] == "hi").await;
    b.event_where("chat_turn", |e| e["role"] == "assistant" && e["text"] == "hello there").await;
    b.event_where("chat_status", |e| e["working"] == false).await;
    assert_eq!(live.find("chat_session").unwrap().text, "hi");
    live.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bad_arguments_are_refused() {
    let live = live(vec![]).await;
    let mut ws = live.connect().await;
    assert_eq!(live.refused(&mut ws, "chat.send", json!({ "text": "hi" })).await, "start a chat first");
    ws.ok("chat.start", json!({ "model": "test/model" })).await;
    assert_eq!(live.refused(&mut ws, "chat.send", json!({ "text": "   " })).await, "the message is empty");
    live.refused(&mut ws, "chat.send", json!({})).await;
    live.shutdown().await;
}
