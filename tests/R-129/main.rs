//! R-129: chat_status events reach both clients when a chat run starts, before each model call and when it ends, with working, context_length, max_tokens and reasoning.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use common::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn status_is_heard_by_both() {
    let live = live(vec![reply("hello", 1, 1)]).await;
    let (mut a, mut b) = live.connect_pair().await;
    a.ok("chat.start", json!({ "model": "test/model" })).await;
    a.ok("chat.send", json!({ "text": "hi" })).await;
    for ws in [&mut a, &mut b] {
        let start = ws.event("chat_status").await;
        assert_eq!(start, json!({ "event": "chat_status", "working": true, "context_length": null, "max_tokens": null, "reasoning": null }));
        let call = ws.event("chat_status").await;
        assert_eq!((call["working"].clone(), call["max_tokens"].clone(), call["reasoning"].clone()), (json!(true), json!(32000), json!(true)));
        assert!(call["context_length"].as_u64().unwrap() > 0);
        let end = ws.event("chat_status").await;
        assert_eq!(end, json!({ "event": "chat_status", "working": false, "context_length": call["context_length"], "max_tokens": 32000, "reasoning": true }));
    }
    live.shutdown().await;
}
