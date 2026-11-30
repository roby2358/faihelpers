//! R-109: chat.start creates the chat docmem, replacing the one there is, and returns its id; no key, an empty model and a missing argument are error replies.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use common::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn starts_and_replaces_the_chat() {
    let live = live(vec![reply("hello", 1, 1)]).await;
    let (mut a, mut b) = live.connect_pair().await;
    assert_eq!(a.ok("chat.start", json!({ "model": "test/model" })).await, json!("chat_session"));
    assert_eq!(live.find("chat_session").unwrap().context_type, "chat_session");
    b.event("roots_changed").await;
    a.ok("chat.send", json!({ "text": "hi" })).await;
    a.event_where("chat_status", |e| e["working"] == false).await;
    assert_eq!(live.children("chat_session").len(), 2);
    a.ok("chat.start", json!({ "model": "test/model" })).await;
    assert!(live.children("chat_session").is_empty());
    live.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bad_arguments_are_refused() {
    let live = live(vec![]).await;
    let mut ws = live.connect().await;
    live.refused(&mut ws, "chat.start", json!({ "model": "  " })).await;
    live.refused(&mut ws, "chat.start", json!({})).await;
    live.shutdown().await;
    let keyless = live_on(memory_store(), vec![], false).await;
    let mut ws = keyless.connect().await;
    assert_eq!(keyless.refused(&mut ws, "chat.start", json!({ "model": "test/model" })).await, "OPENROUTER_API_KEY is not set");
    keyless.shutdown().await;
}
