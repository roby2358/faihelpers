//! R-111: chat.continue sends "Please continue."; no started chat and malformed args are error replies.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use common::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn continues() {
    let live = live(vec![reply("more", 1, 1)]).await;
    let mut ws = live.connect().await;
    assert_eq!(live.refused(&mut ws, "chat.continue", json!({})).await, "start a chat first");
    ws.ok("chat.start", json!({ "model": "test/model" })).await;
    live.refused(&mut ws, "chat.continue", json!({ "text": "x" })).await;
    assert_eq!(ws.ok("chat.continue", json!({})).await, json!(null));
    ws.event_where("chat_turn", |e| e["role"] == "user" && e["text"] == "Please continue.").await;
    ws.event_where("chat_status", |e| e["working"] == false).await;
    live.shutdown().await;
}
