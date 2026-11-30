//! R-102: node.add_summary puts a summary over a sibling range and both clients hear docmem_changed with it; a missing argument and a missing start are error replies.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn adds_a_summary() {
    let live = live(vec![]).await;
    let (mut a, mut b) = live.connect_pair().await;
    a.ok("docmem.create", json!({ "id": "d" })).await;
    let first = a.ok("node.create", note_args("d", "first")).await;
    let second = a.ok("node.create", note_args("d", "second")).await;
    let args = json!({ "context_type": "summary", "context_name": "s", "context_value": "", "text": "both", "start": first["id"], "end": second["id"] });
    let summary = a.ok("node.add_summary", args).await;
    let under: Vec<String> = live.children(summary["id"].as_str().unwrap()).into_iter().map(|n| n.text).collect();
    assert_eq!(under, ["first", "second"]);
    b.event_where("docmem_changed", |e| e["node"]["id"] == summary["id"]).await;
    live.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bad_arguments_and_missing_nodes_are_refused() {
    let live = live(vec![]).await;
    let mut ws = live.connect().await;
    ws.ok("docmem.create", json!({ "id": "d" })).await;
    let n = ws.ok("node.create", note_args("d", "n")).await;
    let missing_end = json!({ "context_type": "summary", "context_name": "", "context_value": "", "text": "s", "start": n["id"] });
    live.refused(&mut ws, "node.add_summary", missing_end).await;
    let missing_start = json!({ "context_type": "summary", "context_name": "", "context_value": "", "text": "s", "start": "nope", "end": n["id"] });
    live.refused(&mut ws, "node.add_summary", missing_start).await;
    live.shutdown().await;
}
