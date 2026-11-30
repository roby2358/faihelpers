//! R-93: docmem.search returns {hits, truncated} with node, path and snippet; a missing or unknown mode and a missing node are error replies.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn searches() {
    let live = live(vec![]).await;
    let mut ws = live.connect().await;
    ws.ok("docmem.create", json!({ "id": "d" })).await;
    let a = ws.ok("node.create", note_args("d", "The cat sat.")).await;
    ws.ok("node.create", note_args("d", "A dog ran.")).await;
    let found = ws.ok("docmem.search", json!({ "id": "d", "pattern": "CAT", "mode": "literal" })).await;
    assert_eq!(found["truncated"], json!(false));
    let hits = found["hits"].as_array().unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0]["node"]["id"], a["id"]);
    assert_eq!(hits[0]["path"], json!(["d", a["id"]]));
    assert_eq!(hits[0]["snippet"], json!("The cat sat."));
    live.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bad_arguments_and_missing_nodes_are_refused() {
    let live = live(vec![]).await;
    let mut ws = live.connect().await;
    ws.ok("docmem.create", json!({ "id": "d" })).await;
    live.refused(&mut ws, "docmem.search", json!({ "id": "d", "pattern": "x" })).await;
    live.refused(&mut ws, "docmem.search", json!({ "id": "d", "pattern": "x", "mode": "fuzzy" })).await;
    live.refused(&mut ws, "docmem.search", json!({ "id": "nope", "pattern": "x", "mode": "literal" })).await;
    live.shutdown().await;
}
