//! R-105: toml.import imports one or several docmems, returns their root ids, and both clients hear roots_changed and docmem_changed; a faulty file and a missing argument are error replies.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn imports_docmems() {
    let live = live(vec![]).await;
    let (mut a, mut b) = live.connect_pair().await;
    let one = "[d]\nparent-node-id=\ncontext=\"root:purpose:document\"\ncontent=\"\"\n\n[n1]\nparent-node-id=d\ncontext=\"note::\"\ncontent=\"hello\"\n";
    assert_eq!(a.ok("toml.import", json!({ "text": one })).await, json!(["d"]));
    b.event("roots_changed").await;
    b.event_where("docmem_changed", |e| e["root"] == "d" && e["node"].is_null()).await;
    assert_eq!(live.find("n1").unwrap().text, "hello");
    a.ok("docmem.create", json!({ "id": "e" })).await;
    let dump = a.ok("toml.export_all", json!({})).await;
    let ids = a.ok("toml.import", json!({ "text": dump })).await;
    assert_eq!(ids, json!(["root-prompt", "d", "e"]));
    live.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn faulty_files_are_refused() {
    let live = live(vec![]).await;
    let mut ws = live.connect().await;
    let orphan = "[d]\nparent-node-id=\ncontext=\"root:purpose:document\"\n\n[n1]\nparent-node-id=gone\ncontext=\"note::\"\n";
    assert!(live.refused(&mut ws, "toml.import", json!({ "text": orphan })).await.contains("gone"));
    live.refused(&mut ws, "toml.import", json!({})).await;
    live.shutdown().await;
}
