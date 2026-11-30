//! R-113: chat.status returns {working, model, last_request}; malformed args are an error reply.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use common::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn reports_the_chat() {
    let gate = new_gate();
    let live = live(vec![gated(&gate, "hi", 1, 1)]).await;
    let mut ws = live.connect().await;
    assert_eq!(ws.ok("chat.status", json!({})).await, json!({ "working": false, "model": null, "last_request": null }));
    ws.ok("chat.start", json!({ "model": "test/model" })).await;
    ws.ok("chat.send", json!({ "text": "hello" })).await;
    live.until_calls(1).await;
    assert_eq!(ws.ok("chat.status", json!({})).await["working"], json!(true));
    gate.notify_one();
    ws.event_where("chat_status", |e| e["working"] == false).await;
    let status = ws.ok("chat.status", json!({})).await;
    assert_eq!((status["working"].clone(), status["model"].clone()), (json!(false), json!("test/model")));
    let last = &status["last_request"];
    assert!(last["context_length"].as_u64().unwrap() > 0);
    assert_eq!((last["max_tokens"].clone(), last["reasoning"].clone()), (json!(32000), json!(true)));
    live.refused(&mut ws, "chat.status", json!({ "x": 1 })).await;
    live.shutdown().await;
}
