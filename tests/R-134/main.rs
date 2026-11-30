//! R-134 Event chat_error: a chat run that ends with an error sends chat_error, then chat_status with working false; a stopped run sends none.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use common::*;
use faihelpers::model::{ModelError, REQUEST};
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_model_error_is_sent_to_every_client() {
    let live = live(vec![Step::Fail(ModelError::api("400", REQUEST))]).await;
    let (mut a, mut b) = live.connect_pair().await;
    a.ok("chat.start", json!({ "model": "test/model" })).await;
    a.ok("chat.send", json!({ "text": "hello" })).await;
    for ws in [&mut a, &mut b] {
        let error = ws.event("chat_error").await;
        assert_eq!(error["chat"], json!("chat_session"));
        assert_eq!(error["message"], json!(ModelError::api("400", REQUEST).to_string()));
        assert_eq!(error.as_object().unwrap().len(), 3);
        // The error comes before the status that says the run ended.
        let kept = ws.kept();
        assert!(kept.iter().all(|e| !(e["event"] == "chat_status" && e["working"] == false)), "status before error: {kept:?}");
        ws.event_where("chat_status", |e| e["working"] == false).await;
    }
    live.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_turn_limit_is_sent() {
    let call = fenced("docmem_structure(\"root-prompt\")");
    let steps = (0..faihelpers::agent_loop::MAX_DEPTH).map(|_| reply(&call, 1, 1)).collect();
    let live = live(steps).await;
    let mut ws = live.connect().await;
    ws.ok("chat.start", json!({ "model": "test/model" })).await;
    ws.ok("chat.send", json!({ "text": "loop" })).await;
    let error = ws.event("chat_error").await;
    assert!(error["message"].as_str().unwrap().contains("turn limit"), "{error}");
    live.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stopped_run_sends_none() {
    let live = live(vec![Step::Hang]).await;
    let mut ws = live.connect().await;
    ws.ok("chat.start", json!({ "model": "test/model" })).await;
    ws.ok("chat.send", json!({ "text": "think forever" })).await;
    live.until_calls(1).await;
    ws.ok("chat.stop", json!({})).await;
    ws.event_where("chat_status", |e| e["working"] == false).await;
    assert!(ws.kept().iter().all(|e| e["event"] != "chat_error"));
    live.shutdown().await;
}
