//! R-108: seed.reseed puts the shipped content back and both clients hear of it; an id that is not a seed and a missing argument are error replies.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use common::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn reseeds() {
    let live = live(vec![]).await;
    let (mut a, mut b) = live.connect_pair().await;
    let prompt = live.children("root-prompt")[0].clone();
    a.ok("node.update_content", json!({ "id": prompt.id, "text": "edited" })).await;
    assert_eq!(a.ok("seed.reseed", json!({ "id": "root-prompt" })).await, json!(null));
    assert_eq!(live.children("root-prompt")[0].text, SHIPPED_ROOT_PROMPT);
    b.event_where("docmem_changed", |e| e["root"] == "root-prompt" && e["node"].is_null()).await;
    live.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bad_arguments_are_refused() {
    let live = live(vec![]).await;
    let mut ws = live.connect().await;
    ws.ok("docmem.create", json!({ "id": "d" })).await;
    assert_eq!(live.refused(&mut ws, "seed.reseed", json!({ "id": "d" })).await, "d is not a seed docmem");
    live.refused(&mut ws, "seed.reseed", json!({})).await;
    live.shutdown().await;
}
