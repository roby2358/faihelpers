//! R-132 Command chat.stop: during a chat run it cancels the run and a chat_status event follows; with none active it is an error reply.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use common::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stops_a_chat_run() {
    let live = live(vec![Step::Hang]).await;
    let (mut a, mut b) = live.connect_pair().await;
    assert_eq!(live.refused(&mut a, "chat.stop", json!({})).await, "no chat run is active");
    a.ok("chat.start", json!({ "model": "test/model" })).await;
    a.ok("chat.send", json!({ "text": "think forever" })).await;
    live.until_calls(1).await;
    live.refused(&mut a, "chat.stop", json!({ "now": true })).await;
    assert_eq!(a.ok("chat.stop", json!({})).await, json!(null));
    b.event_where("chat_status", |e| e["working"] == false).await;
    assert_eq!(a.ok("chat.status", json!({})).await["working"], json!(false));
    assert_eq!(a.ok("chat.transcript", json!({})).await, json!([{ "role": "user", "text": "think forever" }]));
    live.shutdown().await;
}
