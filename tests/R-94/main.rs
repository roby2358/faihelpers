//! R-94: docmem.create makes a root with context root:purpose:document and both clients hear roots_changed and docmem_changed; a taken id and a missing argument are error replies.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn creates_a_root() {
    let live = live(vec![]).await;
    let (mut a, mut b) = live.connect_pair().await;
    let root = a.ok("docmem.create", json!({ "id": "d" })).await;
    assert_node_shape(&root);
    let fields = (root["id"].clone(), root["parent_id"].clone(), root["text"].clone(), root["order"].clone());
    assert_eq!(fields, (json!("d"), json!(null), json!(""), json!(0.0)));
    let context = (root["context_type"].clone(), root["context_name"].clone(), root["context_value"].clone());
    assert_eq!(context, (json!("root"), json!("purpose"), json!("document")));
    b.event("roots_changed").await;
    assert_eq!(b.event("docmem_changed").await["node"], root);
    live.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bad_arguments_and_taken_ids_are_refused() {
    let live = live(vec![]).await;
    let mut ws = live.connect().await;
    ws.ok("docmem.create", json!({ "id": "d" })).await;
    assert_eq!(live.refused(&mut ws, "docmem.create", json!({ "id": "d" })).await, "Node d already exists");
    live.refused(&mut ws, "docmem.create", json!({})).await;
    live.refused(&mut ws, "docmem.create", json!({ "id": 7 })).await;
    live.shutdown().await;
}
