//! R-79 Fold: a finished task is summarized alone, context summary:task:<done|failed>, the
//! summary or reason as text; the task and its subtree sit beneath it unchanged.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;

#[tokio::test]
async fn a_finished_task_with_children_is_folded_under_one_summary() {
    let mut store = memory_store();
    let tree = build_tasks(&mut store, "work", "{status=queued} A\n  first note :: note::\n  second note :: note::\n{status=done} B");
    let a = tree.id("A");
    let rig = rig(store, vec![reply(&fenced("finish(\"Wrote it\", \"all\")"), 1, 1)]);
    rig.run("work", None).await;
    let top = rig.children("work");
    assert_eq!(top.len(), 2);
    let summary = &top[0];
    assert_eq!(
        (summary.context_type.as_str(), summary.context_name.as_str(), summary.context_value.as_str(), summary.text.as_str()),
        ("summary", "task", "done", "Wrote it all")
    );
    let under: Vec<String> = rig.children(&summary.id).into_iter().map(|n| n.id).collect();
    assert_eq!(under, vec![a.clone()]);
    assert_eq!(texts(&rig.children(&a)), vec!["first note", "second note"]);
    assert_eq!(top[1].id, tree.id("B"));
}

#[tokio::test]
async fn a_failed_task_is_folded_with_the_reason() {
    let mut store = memory_store();
    let tree = build_tasks(&mut store, "work", "{status=queued, attempts=2, failures=2} A");
    let rig = rig(store, vec![reply("no tools", 1, 1), reply("no tools", 1, 1), reply("no tools", 1, 1)]);
    rig.run("work", None).await;
    let summary = &rig.children("work")[0];
    assert_eq!((summary.context_value.as_str(), summary.text.as_str()), ("failed", "no progress"));
    assert_eq!(rig.children(&summary.id)[0].id, tree.id("A"));
    assert_eq!(rig.state(&tree.id("A")).get("status"), Some("failed"));
}
