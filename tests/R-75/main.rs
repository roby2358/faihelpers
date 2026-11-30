//! R-75 Run a task: counters start at 0, attempts rises by one, the chat is reused when the
//! key names a chat docmem and replaced otherwise, and the model and lens are the task's.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::chat::is_chat;

fn finish() -> Step {
    reply(&fenced("finish(\"done\")"), 3, 4)
}

#[tokio::test]
async fn a_first_run_starts_the_counters_at_zero_and_records_a_new_chat() {
    let mut store = memory_store();
    let tree = build_tasks(&mut store, "work", "{retry_limit=1} A");
    let rig = rig(store, vec![reply(&fenced("suspend()"), 3, 4)]);
    rig.run("work", None).await;
    let state = rig.state(&tree.id("A"));
    assert_eq!(state.get("attempts"), Some("1"));
    assert_eq!(state.get("failures"), Some("1"));
    assert_eq!((state.get("tokens_in"), state.get("tokens_out")), (Some("3"), Some("4")));
    let chat = state.get("chat").unwrap().to_string();
    assert!(chat.starts_with("chat_") && chat.len() == "chat_".len() + 8, "{chat}");
    assert!(is_chat(&rig.node(&chat)));
    assert_eq!(rig.node(&chat).text, format!("task {}", tree.id("A")));
}

#[tokio::test]
async fn a_rerun_with_a_valid_chat_key_continues_that_chat() {
    let mut store = memory_store();
    faihelpers::chat::create_chat_session(&mut store, "chat_old").unwrap();
    let tree = build_tasks(&mut store, "work", "{status=queued, attempts=2, failures=1, chat=chat_old, tokens_in=10, tokens_out=20} A");
    let rig = rig(store, vec![finish()]);
    rig.run("work", None).await;
    let state = rig.state(&tree.id("A"));
    assert_eq!(state.get("chat"), Some("chat_old"));
    assert_eq!(state.get("attempts"), Some("3"));
    assert_eq!((state.get("tokens_in"), state.get("tokens_out")), (Some("13"), Some("24")));
    assert_eq!(rig.children("chat_old").len(), 3, "task message, reply, outputs");
}

#[tokio::test]
async fn a_rerun_whose_chat_was_deleted_gets_a_new_chat() {
    let mut store = memory_store();
    let tree = build_tasks(&mut store, "work", "{status=queued, attempts=1, failures=0, chat=chat_gone} A\nnot a chat :: note::");
    let rig = rig(store, vec![finish()]);
    rig.run("work", None).await;
    let chat = rig.state(&tree.id("A")).get("chat").unwrap().to_string();
    assert_ne!(chat, "chat_gone");
    assert!(is_chat(&rig.node(&chat)));
}

#[tokio::test]
async fn a_chat_key_naming_a_node_that_is_not_a_chat_is_replaced() {
    let mut store = memory_store();
    docmem(&mut store, "chat_fake");
    let tree = build_tasks(&mut store, "work", "{status=queued, chat=chat_fake} A");
    let rig = rig(store, vec![finish()]);
    rig.run("work", None).await;
    assert_ne!(rig.state(&tree.id("A")).get("chat"), Some("chat_fake"));
}

#[tokio::test]
async fn the_model_and_lens_are_the_tasks() {
    let mut store = memory_store();
    docmem(&mut store, "voice");
    append(&mut store, "voice", "Write tersely.");
    build_tasks(&mut store, "work", "{status=queued, model=other/model} A :: task:voice:\n{status=queued} B");
    let rig = rig(store, vec![finish(), finish()]);
    rig.run("work", None).await;
    assert_eq!(*rig.models.lock().unwrap(), vec!["other/model", "test/model"]);
    assert!(rig.request_texts(0).contains(&"Write tersely.".to_string()));
    assert!(!rig.request_texts(1).contains(&"Write tersely.".to_string()));
}

#[tokio::test]
async fn the_task_is_marked_running_while_its_worker_runs() {
    let mut store = memory_store();
    let tree = build_tasks(&mut store, "work", "A");
    let a = tree.id("A");
    let rig = rig(store, vec![]);
    let memory = rig.memory.clone();
    let seen = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let sink = seen.clone();
    let id = a.clone();
    rig.client.push(act(move || *sink.lock().unwrap() = memory.lock().unwrap().store.require(&id).unwrap().text, &fenced("finish(\"x\")"), 1, 1));
    rig.run("work", None).await;
    let text = seen.lock().unwrap().clone();
    assert!(text.starts_with("{status=running, attempts=1, failures=0, tokens_in=0, tokens_out=0, chat=chat_"), "{text}");
}
