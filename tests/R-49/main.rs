//! R-49 Write ownership by node: while a task runs, the user appends a task under the root
//! and the worker edits other nodes; no optimistic-lock error reaches either, and the
//! appended task runs later.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;

#[tokio::test]
async fn an_append_during_a_run_collides_with_nothing_and_runs_later() {
    let mut store = memory_store();
    docmem(&mut store, "story");
    let scene = append(&mut store, "story", "scene one");
    build_tasks(&mut store, "work", "{status=queued} A");
    let rig = rig(store, vec![]);
    let supervisor = rig.supervisor.clone();
    rig.client.push(act(
        move || {
            supervisor.add_task("work", "Later", "").unwrap();
        },
        &fenced(&format!("docmem_update_content(\"{}\", \"scene one, revised\")\ndocmem_create_node(\"append-child\", \"story\", \"note\", \"\", \"\", \"scene two\")", scene.id)),
        1,
        1,
    ));
    rig.client.push(reply(&fenced("finish(\"a\")"), 1, 1));
    rig.client.push(reply(&fenced("finish(\"later\")"), 1, 1));
    rig.run("work", None).await;
    let log = rig.log();
    assert!(log.iter().all(|l| !l.contains("Optimistic lock") && !l.starts_with("harness error")), "{log:?}");
    let outputs = rig.request_texts(1);
    assert!(outputs.iter().all(|t| !t.contains("Optimistic lock")), "{outputs:?}");
    let folded: Vec<String> = rig.children("work").into_iter().map(|n| n.text).collect();
    assert_eq!(folded, vec!["a", "later"]);
}
