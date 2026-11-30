//! R-112: chat.transcript returns the chat messages, role and text, in order; malformed args are an error reply.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use common::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn returns_the_transcript() {
    let live = live(vec![reply(&fenced("hello_world()"), 1, 1), reply("done", 1, 1)]).await;
    let mut ws = live.connect().await;
    assert_eq!(ws.ok("chat.transcript", json!({})).await, json!([]));
    ws.ok("chat.start", json!({ "model": "test/model" })).await;
    ws.ok("chat.send", json!({ "text": "greet" })).await;
    ws.event_where("chat_status", |e| e["working"] == false).await;
    let transcript = ws.ok("chat.transcript", json!({})).await;
    assert_eq!(
        transcript,
        json!([
            { "role": "user", "text": "greet" },
            { "role": "assistant", "text": fenced("hello_world()") },
            { "role": "user", "text": "hello_world: Hello, World!" },
            { "role": "assistant", "text": "done" },
        ])
    );
    live.refused(&mut ws, "chat.transcript", json!({ "x": 1 })).await;
    live.shutdown().await;
}
