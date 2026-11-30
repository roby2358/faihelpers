//! R-136: tasks.tree returns the task docmem's nodes in preorder like tree.get, each task node with state (the block's keys and values, in block order) and instruction (the text after the block); other nodes carry neither; a root that is not a task docmem and a missing argument are error replies.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn splits_state_from_instruction() {
    let live = live(vec![]).await;
    let mut ws = live.connect().await;
    let ids = task_docmem(&mut ws, &["Write the intro", "Second"]).await;
    ws.ok("node.update_content", json!({ "id": ids[1], "text": "{status=queued, read=a b, note=x=y}\nline one\nline two" })).await;
    let summary = ws.ok("node.add_summary", json!({ "context_type": "summary", "context_name": "", "context_value": "done", "text": "s", "start": ids[0], "end": ids[0] })).await;
    let tree = ws.ok("tasks.tree", json!({ "root": "work" })).await;
    let plain = ws.ok("tree.get", json!({ "root": "work" })).await;
    let nodes = tree.as_array().unwrap();
    let ids_in_order: Vec<&str> = nodes.iter().map(|n| n["id"].as_str().unwrap()).collect();
    let plain_ids: Vec<&str> = plain.as_array().unwrap().iter().map(|n| n["id"].as_str().unwrap()).collect();
    assert_eq!(ids_in_order, plain_ids);
    let by_id = |id: &str| nodes.iter().find(|n| n["id"] == id).unwrap();
    let second = by_id(&ids[1]);
    assert_eq!(second["state"], json!({ "status": "queued", "read": "a b", "note": "x=y" }));
    let keys: Vec<&String> = second["state"].as_object().unwrap().keys().collect();
    assert_eq!(keys, ["status", "read", "note"]);
    assert_eq!(second["instruction"], json!("line one\nline two"));
    let first = by_id(&ids[0]);
    assert_eq!((first["state"].clone(), first["instruction"].clone()), (json!({ "status": "queued" }), json!("Write the intro")));
    for other in [by_id("work"), by_id(summary["id"].as_str().unwrap())] {
        assert!(other.get("state").is_none() && other.get("instruction").is_none(), "{other}");
    }
    live.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bad_arguments_are_refused() {
    let live = live(vec![]).await;
    let mut ws = live.connect().await;
    ws.ok("docmem.create", json!({ "id": "plain" })).await;
    assert_eq!(live.refused(&mut ws, "tasks.tree", json!({ "root": "plain" })).await, "plain is not a task docmem");
    live.refused(&mut ws, "tasks.tree", json!({})).await;
    live.refused(&mut ws, "tasks.tree", json!({ "root": "nope" })).await;
    live.shutdown().await;
}
