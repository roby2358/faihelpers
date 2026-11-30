//! R-96: node.create places a node and both clients hear docmem_changed with it; a bad mode, a missing argument and a missing anchor are error replies.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn creates_a_node() {
    let live = live(vec![]).await;
    let (mut a, mut b) = live.connect_pair().await;
    a.ok("docmem.create", json!({ "id": "d" })).await;
    let first = a.ok("node.create", note_args("d", "first")).await;
    let before = json!({ "mode": "before", "anchor": first["id"], "context_type": "note", "context_name": "n", "context_value": "v", "text": "zero" });
    let zero = a.ok("node.create", before).await;
    assert_node_shape(&zero);
    assert_eq!((zero["parent_id"].clone(), zero["context_name"].clone()), (json!("d"), json!("n")));
    assert!(zero["order"].as_f64().unwrap() < first["order"].as_f64().unwrap());
    let event = b.event_where("docmem_changed", |e| e["node"]["id"] == zero["id"]).await;
    assert_eq!(event["root"], "d");
    live.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bad_arguments_and_missing_nodes_are_refused() {
    let live = live(vec![]).await;
    let mut ws = live.connect().await;
    ws.ok("docmem.create", json!({ "id": "d" })).await;
    let mut bad_mode = note_args("d", "x");
    bad_mode["mode"] = json!("inside");
    live.refused(&mut ws, "node.create", bad_mode).await;
    let mut missing = note_args("d", "x");
    missing.as_object_mut().unwrap().remove("text");
    live.refused(&mut ws, "node.create", missing).await;
    assert_eq!(live.refused(&mut ws, "node.create", note_args("nope", "x")).await, "Node nope not found");
    live.shutdown().await;
}
