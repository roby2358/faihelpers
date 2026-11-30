//! R-101: node.copy copies a subtree, into another docmem too, and both clients hear docmem_changed with the copy; a bad mode, a missing argument and a missing source are error replies.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn copies_a_subtree() {
    let live = live(vec![]).await;
    let (mut a, mut b) = live.connect_pair().await;
    a.ok("docmem.create", json!({ "id": "d" })).await;
    a.ok("docmem.create", json!({ "id": "e" })).await;
    let n = a.ok("node.create", note_args("d", "parent")).await;
    a.ok("node.create", note_args(n["id"].as_str().unwrap(), "child")).await;
    let copy = a.ok("node.copy", json!({ "mode": "append-child", "id": n["id"], "target": "e" })).await;
    assert_ne!(copy["id"], n["id"]);
    assert_eq!((copy["parent_id"].clone(), copy["text"].clone()), (json!("e"), json!("parent")));
    assert_eq!(live.children(copy["id"].as_str().unwrap())[0].text, "child");
    b.event_where("docmem_changed", |e| e["root"] == "e" && e["node"]["id"] == copy["id"]).await;
    live.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bad_arguments_and_missing_nodes_are_refused() {
    let live = live(vec![]).await;
    let mut ws = live.connect().await;
    ws.ok("docmem.create", json!({ "id": "d" })).await;
    let n = ws.ok("node.create", note_args("d", "n")).await;
    live.refused(&mut ws, "node.copy", json!({ "mode": "over", "id": n["id"], "target": "d" })).await;
    live.refused(&mut ws, "node.copy", json!({ "id": n["id"], "target": "d" })).await;
    live.refused(&mut ws, "node.copy", json!({ "mode": "append-child", "id": "nope", "target": "d" })).await;
    live.shutdown().await;
}
