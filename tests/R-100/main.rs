//! R-100: node.move moves a node within its docmem and both clients hear docmem_changed with it; a bad mode, a move across docmems, a missing argument and a missing target are error replies.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn moves_a_node() {
    let live = live(vec![]).await;
    let (mut a, mut b) = live.connect_pair().await;
    a.ok("docmem.create", json!({ "id": "d" })).await;
    let first = a.ok("node.create", note_args("d", "first")).await;
    let second = a.ok("node.create", note_args("d", "second")).await;
    let moved = a.ok("node.move", json!({ "mode": "before", "id": second["id"], "target": first["id"] })).await;
    assert!(moved["order"].as_f64().unwrap() < first["order"].as_f64().unwrap());
    b.event_where("docmem_changed", |e| e["node"]["id"] == second["id"] && e["node"]["order"] == moved["order"]).await;
    live.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bad_arguments_and_missing_nodes_are_refused() {
    let live = live(vec![]).await;
    let mut ws = live.connect().await;
    ws.ok("docmem.create", json!({ "id": "d" })).await;
    ws.ok("docmem.create", json!({ "id": "e" })).await;
    let n = ws.ok("node.create", note_args("d", "n")).await;
    live.refused(&mut ws, "node.move", json!({ "mode": "under", "id": n["id"], "target": "d" })).await;
    live.refused(&mut ws, "node.move", json!({ "mode": "append-child", "id": n["id"], "target": "e" })).await;
    live.refused(&mut ws, "node.move", json!({ "mode": "append-child", "id": n["id"] })).await;
    live.refused(&mut ws, "node.move", json!({ "mode": "append-child", "id": n["id"], "target": "nope" })).await;
    live.shutdown().await;
}
