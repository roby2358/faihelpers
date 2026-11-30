//! R-107: seed.list returns the seed docmem ids; malformed args are an error reply.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn lists_the_seeds() {
    let live = live(vec![]).await;
    let mut ws = live.connect().await;
    assert_eq!(ws.ok("seed.list", json!({})).await, json!(["root-prompt"]));
    live.refused(&mut ws, "seed.list", json!({ "id": "x" })).await;
    live.shutdown().await;
}
