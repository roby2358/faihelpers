//! Integration: the server on an ephemeral port with a scripted model source. One command
//! of each group over a WebSocket, the reply shapes, a node edit seen by a second client,
//! and a harness run that finishes after the client that started it disconnects.

#[allow(dead_code)]
mod common;

use std::sync::Arc;

use common::server::*;
use common::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn one_command_of_each_group_over_the_socket() {
    let gate = Arc::new(tokio::sync::Notify::new());
    let live = live(vec![gated(&gate, &finish_done(), 7, 3), Step::Hang]).await;
    let mut a = live.connect().await;
    let mut b = live.connect().await;

    // Roots: every root, each in the node wire shape.
    let roots = a.ok("roots.list", json!({})).await;
    let ids: Vec<&str> = roots.as_array().unwrap().iter().map(|r| r["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["root-prompt"]);
    assert_node_shape(&roots[0]);

    // Node edit: the other client hears of it.
    a.ok("docmem.create", json!({ "id": "notes" })).await;
    let note = a.ok("node.create", note_args("notes", "first")).await;
    let note_id = note["id"].as_str().unwrap().to_string();
    let edited = a.ok("node.update_content", json!({ "id": note_id, "text": "edited" })).await;
    assert_eq!(edited["text"], "edited");
    let event = b.event_where("docmem_changed", |e| e["node"]["id"] == note_id.as_str() && e["node"]["text"] == "edited").await;
    assert_eq!(event["root"], "notes");

    // TOML: export, delete, import gives the docmem back.
    let toml = a.ok("toml.export", json!({ "root": "notes" })).await;
    a.ok("docmem.delete", json!({ "id": "notes" })).await;
    assert_eq!(a.ok("toml.import", json!({ "text": toml })).await, json!(["notes"]));
    let tree = a.ok("tree.get", json!({ "root": "notes" })).await;
    assert_eq!(tree[1]["text"], "edited");

    // Add task.
    a.ok("tasks.create", json!({ "id": "work" })).await;
    let task = a.ok("tasks.add", json!({ "root": "work", "text": "Write it", "lens": "" })).await;
    assert_eq!(task["text"], "{status=queued}\nWrite it");

    // Harness start; the starting client leaves while the model call is in flight.
    assert_eq!(a.ok("tasks.start", json!({ "root": "work", "model": "test/model", "budget": null })).await, json!(null));
    live.until_calls(1).await;
    a.close().await;
    live.until_clients(1).await;
    gate.notify_one();
    b.event_where("harness", |e| e["state"] == "stopped").await;
    let folded = live.children("work");
    assert_eq!((folded[0].context_type.as_str(), folded[0].context_value.as_str()), ("summary", "done"));
    let status = b.ok("tasks.status", json!({})).await;
    assert_eq!((status["state"].clone(), status["spent"].clone()), (json!("stopped"), json!(10)));

    // Harness stop during a model call that never answers.
    b.ok("tasks.add", json!({ "root": "work", "text": "Hang", "lens": "" })).await;
    b.ok("tasks.start", json!({ "root": "work", "model": "test/model", "budget": 100 })).await;
    live.until_calls(2).await;
    assert_eq!(b.ok("tasks.stop", json!({})).await, json!(null));
    b.event_where("harness", |e| e["state"] == "stopped").await;

    // Malformed and unknown messages get error replies and the socket stays open.
    b.send_text("not json").await;
    let reply = b.next_reply().await;
    assert_eq!((reply["id"].clone(), reply["ok"].clone()), (json!(null), json!(false)));
    assert!(b.err("no.such", json!({})).await.contains("unknown command"));
    b.ok("roots.list", json!({})).await;
    live.shutdown().await;
}
