//! R-104: toml.export_all returns every docmem, each led by a comment naming its root; malformed args are an error reply.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn exports_every_docmem() {
    let live = live(vec![]).await;
    let mut ws = live.connect().await;
    ws.ok("docmem.create", json!({ "id": "d" })).await;
    let dump = ws.ok("toml.export_all", json!({})).await;
    let text = dump.as_str().unwrap();
    assert_eq!(text, live.dump());
    assert!(text.contains("# docmem root-prompt") && text.contains("# docmem d"));
    live.refused(&mut ws, "toml.export_all", json!({ "root": "d" })).await;
    live.shutdown().await;
}
