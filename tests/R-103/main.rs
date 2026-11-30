//! R-103: toml.export returns the docmem in the interchange format; a missing argument, a missing root and a non-root are error replies.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn exports_and_refuses() {
    let live = live(vec![]).await;
    let mut ws = live.connect().await;
    ws.ok("docmem.create", json!({ "id": "d" })).await;
    let n = ws.ok("node.create", note_args("d", "line one")).await;
    let toml = ws.ok("toml.export", json!({ "root": "d" })).await;
    let expected = format!("[d]\nparent-node-id=\ncontext=\"root:purpose:document\"\ncontent=\"\"\n\n[{id}]\nparent-node-id=d\ncontext=\"note::\"\ncontent=\"line one\"\n", id = n["id"].as_str().unwrap());
    assert_eq!(toml.as_str().unwrap(), live.server.memory().lock().unwrap().store.export_toml("d").unwrap());
    assert_eq!(toml.as_str().unwrap().trim_end(), expected.trim_end());
    live.refused(&mut ws, "toml.export", json!({})).await;
    live.refused(&mut ws, "toml.export", json!({ "root": "nope" })).await;
    live.refused(&mut ws, "toml.export", json!({ "root": n["id"] })).await;
    live.shutdown().await;
}
