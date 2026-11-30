//! R-85 Requests and events: one reply per message with the same id; unknown commands, bad args and malformed messages are error replies that leave the socket open; events reach the other client; a new connection is sent nothing until it asks.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_message_gets_one_reply() {
    let live = live(vec![]).await;
    let (mut a, mut b) = live.connect_pair().await;
    a.send_text(r#"{"id": "req-1", "cmd": "seed.list", "args": {}}"#).await;
    assert_eq!(a.next_reply().await, json!({ "id": "req-1", "ok": true, "result": ["root-prompt"] }));
    assert_eq!(a.err("no.such.command", json!({})).await, "unknown command: no.such.command");
    assert!(a.err("node.get", json!({ "node": "x" })).await.starts_with("node.get: bad args"));
    let cases = [
        ("{not json", json!(null)),
        ("[1, 2]", json!(null)),
        (r#"{"id": 9, "args": {}}"#, json!(9)),
        (r#"{"id": 10, "cmd": "roots.list"}"#, json!(10)),
        (r#"{"id": 11, "cmd": "roots.list", "args": []}"#, json!(11)),
    ];
    for (text, id) in cases {
        a.send_text(text).await;
        let reply = a.next_reply().await;
        assert_eq!((reply["id"].clone(), reply["ok"].clone()), (id, json!(false)), "{text}");
        assert!(reply["error"].is_string());
    }
    a.ok("docmem.create", json!({ "id": "d" })).await;
    let n = a.ok("node.create", note_args("d", "x")).await;
    b.event_where("docmem_changed", |e| e["node"]["id"] == n["id"]).await;
    let mut late = live.connect().await;
    late.send_text(r#"{"id": 1, "cmd": "seed.list", "args": {}}"#).await;
    assert_eq!(late.next_message().await["id"], json!(1), "the first message to a new connection is its reply");
    live.shutdown().await;
}
