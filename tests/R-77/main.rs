//! R-77 Task message: the invocation line with both ids, a blank line, the fixed paragraph.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::harness::task_message;

const EXPECTED: &str = "$ System.task(\"t1\", chat=\"chat_x\")\n\nYou are running task t1 in the task docmem shown in your context. The task's text begins with a {key=value} state block, then your instruction. Do the instruction yourself, then call finish(summary). Every response must run commands or call suspend() or finish(). Only if the instruction is genuinely too large for one run, create child task nodes (context_type \"task\", text starting with {status=queued}) under your node and call suspend(); they run next, then you run again once they are folded. A child must do a part of your instruction, never restate it. Tasks queued after yours run in order once you finish; do not recreate them. To run later, move your node after a later sibling and call suspend().";

#[test]
fn the_text_is_exact() {
    assert_eq!(task_message("t1", "chat_x"), EXPECTED);
}

#[tokio::test]
async fn it_is_the_first_user_message_of_a_task_run() {
    let mut store = memory_store();
    let tree = build_tasks(&mut store, "work", "A");
    let rig = rig(store, vec![reply(&fenced("finish(\"a\")"), 1, 1)]);
    rig.run("work", None).await;
    let a = tree.id("A");
    let chat = rig.state(&a).get("chat").unwrap().to_string();
    assert_eq!(rig.children(&chat)[0].text, task_message(&a, &chat));
}
