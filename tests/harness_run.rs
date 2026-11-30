//! Integration: a three-task docmem runs to completion with a scripted model client, and
//! the tree ends folded: one done summary per task, each over its task.

#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::*;

#[tokio::test]
async fn three_tasks_run_to_completion_and_fold() {
    let mut store = memory_store();
    let tree = build_tasks(&mut store, "work", "{status=queued} Outline\n{status=queued} Draft\n{status=queued} Revise");
    let steps = vec![
        reply(&fenced("docmem_create(\"story\")\nfinish(\"outlined\")"), 10, 1),
        reply(&fenced("docmem_create_node(\"append-child\", \"story\", \"scene\", \"\", \"\", \"It began.\")"), 20, 2),
        reply(&fenced("finish(\"drafted\")"), 30, 3),
        reply("Nothing to do?", 40, 4),
        reply(&fenced("finish(\"revised\")"), 50, 5),
    ];
    let rig = rig(store, steps);
    rig.run("work", Some(10_000)).await;

    let summaries = rig.children("work");
    let shape: Vec<(String, String, String)> = summaries
        .iter()
        .map(|s| (format!("{}:{}:{}", s.context_type, s.context_name, s.context_value), s.text.clone(), rig.children(&s.id)[0].id.clone()))
        .collect();
    let done = "summary:task:done".to_string();
    assert_eq!(
        shape,
        vec![
            (done.clone(), "outlined".to_string(), tree.id("Outline")),
            (done.clone(), "drafted".to_string(), tree.id("Draft")),
            (done, "revised".to_string(), tree.id("Revise")),
        ]
    );
    for (name, tokens) in [("Outline", ("10", "1")), ("Draft", ("50", "5")), ("Revise", ("90", "9"))] {
        let state = rig.state(&tree.id(name));
        assert_eq!(
            (state.get("status"), state.get("attempts"), state.get("failures"), state.get("tokens_in"), state.get("tokens_out")),
            (Some("done"), Some("1"), Some("0"), Some(tokens.0), Some(tokens.1)),
            "{name}"
        );
    }
    assert!(rig.node("work").text.starts_with("{read=story, updated="));
    assert_eq!(texts(&rig.children("story")), vec!["It began."]);
    let status = rig.supervisor.status();
    assert_eq!((status.state, status.current, status.spent), (HarnessState::Stopped, None, 165));
    assert_eq!(rig.log().last().unwrap(), "no eligible task; stopped");
}
