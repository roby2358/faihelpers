//! R-92: docmem.structure returns the structure text; a missing argument and a missing node are error replies.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn structures_and_refuses() {
    let live = live(vec![]).await;
    let mut ws = live.connect().await;
    ws.ok("docmem.create", json!({ "id": "d" })).await;
    let a = ws.ok("node.create", note_args("d", "One.")).await;
    let structure = ws.ok("docmem.structure", json!({ "id": "d" })).await;
    let lines: Vec<&str> = structure.as_str().unwrap().lines().collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].starts_with("- d root:purpose:document "));
    assert!(lines[1].starts_with(&format!("  - {} note:: ", a["id"].as_str().unwrap())));
    live.refused(&mut ws, "docmem.structure", json!({})).await;
    live.refused(&mut ws, "docmem.structure", json!({ "id": "nope" })).await;
    live.shutdown().await;
}
