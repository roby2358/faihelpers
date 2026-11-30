//! R-128: chat_turn events reach both clients for each message recorded in the user-facing chat, with chat, role and text.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use common::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn turns_are_heard_by_both() {
    let live = live(vec![reply(&fenced("hello_world()"), 1, 1), reply("bye", 1, 1)]).await;
    let (mut a, mut b) = live.connect_pair().await;
    a.ok("chat.start", json!({ "model": "test/model" })).await;
    a.ok("chat.send", json!({ "text": "hi" })).await;
    let turn = |role: &str, text: &str| json!({ "event": "chat_turn", "chat": "chat_session", "role": role, "text": text });
    let expected = [turn("user", "hi"), turn("assistant", &fenced("hello_world()")), turn("user", "hello_world: Hello, World!"), turn("assistant", "bye")];
    for ws in [&mut a, &mut b] {
        let mut heard = Vec::new();
        while heard.len() < expected.len() {
            heard.push(ws.event("chat_turn").await);
        }
        assert_eq!(heard, expected);
    }
    live.shutdown().await;
}
