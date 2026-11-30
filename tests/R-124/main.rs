//! R-124: docmem_changed reaches both clients once per write, whether a client or a run made it, with root and node.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use common::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_client_write_is_heard_once_by_both() {
    let live = live(vec![]).await;
    let (mut a, mut b) = live.connect_pair().await;
    a.ok("docmem.create", json!({ "id": "d" })).await;
    let n = a.ok("node.create", note_args("d", "x")).await;
    let updated = a.ok("node.update_content", json!({ "id": n["id"], "text": "y" })).await;
    mark(&mut a, &mut [&mut b], "mark").await;
    for ws in [&mut a, &mut b] {
        let heard: Vec<serde_json::Value> =
            ws.kept().into_iter().filter(|e| e["event"] == "docmem_changed" && e["node"]["text"] == "y").collect();
        assert_eq!(heard, [json!({ "event": "docmem_changed", "root": "d", "node": updated })]);
    }
    live.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_chat_run_write_is_heard_by_both() {
    let live = live(vec![reply(&fenced("docmem_create_node(\"append-child\", \"d\", \"note\", \"\", \"\", \"by the agent\")"), 1, 1), reply("done", 1, 1)]).await;
    let (mut a, mut b) = live.connect_pair().await;
    a.ok("docmem.create", json!({ "id": "d" })).await;
    a.ok("chat.start", json!({ "model": "test/model" })).await;
    a.ok("chat.send", json!({ "text": "add a note" })).await;
    for ws in [&mut a, &mut b] {
        ws.event_where("docmem_changed", |e| e["root"] == "d" && e["node"]["text"] == "by the agent").await;
        ws.event_where("docmem_changed", |e| e["root"] == "chat_session" && e["node"]["text"] == "done").await;
    }
    live.shutdown().await;
}
