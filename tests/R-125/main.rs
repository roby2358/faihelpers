//! R-125: roots_changed reaches both clients when a docmem is created or deleted, and carries no other field.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn creation_and_deletion_are_heard_by_both() {
    let live = live(vec![]).await;
    let (mut a, mut b) = live.connect_pair().await;
    a.ok("docmem.create", json!({ "id": "d" })).await;
    for ws in [&mut a, &mut b] {
        assert_eq!(ws.event("roots_changed").await, json!({ "event": "roots_changed" }));
    }
    a.ok("docmem.delete", json!({ "id": "d" })).await;
    mark(&mut a, &mut [&mut b], "mark").await;
    for ws in [&mut a, &mut b] {
        let roots: Vec<serde_json::Value> = ws.kept().into_iter().filter(|e| e["event"] == "roots_changed").collect();
        assert_eq!(roots, [json!({ "event": "roots_changed" }), json!({ "event": "roots_changed" })], "delete, then the mark");
    }
    live.shutdown().await;
}
