//! R-71 Turn cycle: the summary line and the initial message, then model calls and command
//! outputs recorded in order until a terminator, the depth limit, the token limit, a cancel
//! or a model failure; usage summed, and readable after a failure.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::model::{ModelError, SERVICE_RETRYABLE};
use faihelpers::*;
use tokio_util::sync::CancellationToken;

fn s(text: &str) -> String {
    text.to_string()
}

#[tokio::test]
async fn a_finish_ends_the_run_after_the_rest_of_the_block_with_everything_recorded() {
    let memory = memory_with_chat("chat_t");
    let block = fenced("hello_world()\nfinish(\"All done\")\nhello_world()");
    let client = ScriptedClient::new(vec![reply(&fenced("hello_world()"), 10, 2), reply(&block, 20, 3)]);
    let result =
        run_agent(&memory, &client, &mut Router::task(), "chat_t", plain_options(10, CancellationToken::new()), "begin")
            .await
            .unwrap();
    assert_eq!(
        result,
        RunResult {
            reason: Reason::Finish,
            summary: Some(s("All done")),
            final_response: block.clone(),
            work_done: true,
            usage: usage(30, 5),
        }
    );
    let hello = "hello_world: Hello, World!";
    assert_eq!(
        messages(&memory, "chat_t"),
        vec![
            (s("user"), s("begin")),
            (s("assistant"), fenced("hello_world()")),
            (s("user"), s(hello)),
            (s("assistant"), block),
            (s("user"), format!("{hello}\n\nfinish: task finished\n\n{hello}")),
        ]
    );
    assert_eq!(memory.lock().unwrap().store.require("chat_t").unwrap().text, "test run");
}

#[tokio::test]
async fn a_bare_suspend_ends_the_run_with_no_work_done() {
    let memory = memory_with_chat("chat_t");
    let client = ScriptedClient::new(vec![reply(&fenced("suspend()"), 1, 1)]);
    let result =
        run_agent(&memory, &client, &mut Router::task(), "chat_t", plain_options(10, CancellationToken::new()), "go")
            .await
            .unwrap();
    assert_eq!((result.reason, result.summary, result.work_done), (Reason::Suspend, None, false));
}

#[tokio::test]
async fn a_failing_call_after_a_terminator_cancels_it_and_the_run_goes_on() {
    let memory = memory_with_chat("chat_t");
    let client = ScriptedClient::new(vec![
        reply(&fenced("suspend()\ndocmem_delete(\"missing\")"), 1, 1),
        reply(&fenced("suspend()"), 1, 1),
    ]);
    let result =
        run_agent(&memory, &client, &mut Router::task(), "chat_t", plain_options(10, CancellationToken::new()), "go")
            .await
            .unwrap();
    assert_eq!(result.reason, Reason::Suspend);
    assert_eq!(client.calls(), 2);
    let outputs = messages(&memory, "chat_t");
    assert_eq!(outputs[2].1, "suspend: run suspended\n\nerror docmem_delete: Node missing not found (suspend cancelled)");
}

#[tokio::test]
async fn the_depth_limit_ends_the_run() {
    let memory = memory_with_chat("chat_t");
    let client = ScriptedClient::new((0..3).map(|_| reply(&fenced("hello_world()"), 1, 1)).collect());
    let result =
        run_agent(&memory, &client, &mut Router::task(), "chat_t", plain_options(3, CancellationToken::new()), "go")
            .await
            .unwrap();
    assert_eq!((result.reason, result.usage, client.calls()), (Reason::DepthLimit, usage(3, 3), 3));
}

/// Port of the browser's budget loop: every reply is one hello_world() block.
async fn budget_run(token_limit: Option<u64>) -> (RunResult, usize) {
    let memory = memory_with_chat("chat_t");
    let client = ScriptedClient::new((0..10).map(|_| reply(&fenced("hello_world()"), 60, 60)).collect());
    let options = RunOptions { token_limit, ..plain_options(10, CancellationToken::new()) };
    let result = run_agent(&memory, &client, &mut Router::task(), "chat_t", options, "go").await.unwrap();
    (result, client.calls())
}

#[tokio::test]
async fn the_token_limit_ends_the_run_as_budget_before_the_next_model_call() {
    let (result, calls) = budget_run(Some(100)).await;
    assert_eq!((result.reason, result.usage, calls), (Reason::Budget, usage(60, 60), 1));
}

#[tokio::test]
async fn no_token_limit_runs_to_the_depth_limit() {
    let (result, calls) = budget_run(None).await;
    assert_eq!((result.reason, result.usage, calls), (Reason::DepthLimit, usage(600, 600), 10));
}

#[tokio::test]
async fn a_cancel_before_the_run_starts_makes_no_model_call() {
    let memory = memory_with_chat("chat_t");
    let cancel = CancellationToken::new();
    cancel.cancel();
    let client = ScriptedClient::new(vec![]);
    let failure = run_agent(&memory, &client, &mut Router::task(), "chat_t", plain_options(10, cancel), "go")
        .await
        .unwrap_err();
    assert!(matches!(failure.error, RunError::Cancelled));
    assert_eq!(client.calls(), 0);
}

#[tokio::test]
async fn a_cancel_abandons_the_model_call_in_flight() {
    let memory = memory_with_chat("chat_t");
    let cancel = CancellationToken::new();
    let client = ScriptedClient::new(vec![reply(&fenced("hello_world()"), 4, 5), Step::Hang]);
    let to_cancel = cancel.clone();
    let stopper = tokio::spawn(async move { to_cancel.cancel() });
    let failure = run_agent(&memory, &client, &mut Router::task(), "chat_t", plain_options(10, cancel), "go")
        .await
        .unwrap_err();
    stopper.await.unwrap();
    assert!(matches!(failure.error, RunError::Cancelled));
    assert_eq!(failure.usage, usage(4, 5));
}

#[tokio::test]
async fn a_cancel_before_a_command_runs_nothing_and_records_no_outputs() {
    let memory = memory_with_chat("chat_t");
    let cancel = CancellationToken::new();
    let block = fenced("docmem_create(\"made\")");
    let client = ScriptedClient::new(vec![Step::CancelThenReply(cancel.clone(), block.clone())]);
    let failure = run_agent(&memory, &client, &mut Router::task(), "chat_t", plain_options(10, cancel), "go")
        .await
        .unwrap_err();
    assert!(matches!(failure.error, RunError::Cancelled));
    assert!(memory.lock().unwrap().store.find("made").unwrap().is_none());
    assert_eq!(messages(&memory, "chat_t"), vec![(s("user"), s("go")), (s("assistant"), block)]);
}

#[tokio::test]
async fn a_model_failure_ends_the_run_with_the_error_and_the_usage_so_far() {
    let memory = memory_with_chat("chat_t");
    let error = ModelError::api("503", SERVICE_RETRYABLE);
    let client = ScriptedClient::new(vec![reply(&fenced("hello_world()"), 7, 8), Step::Fail(error.clone())]);
    let failure =
        run_agent(&memory, &client, &mut Router::task(), "chat_t", plain_options(10, CancellationToken::new()), "go")
            .await
            .unwrap_err();
    assert!(matches!(&failure.error, RunError::Model(e) if *e == error));
    assert_eq!(failure.usage, usage(7, 8));
    assert_eq!(messages(&memory, "chat_t").len(), 3);
}

#[tokio::test]
async fn each_model_call_is_sent_the_conversation_so_far() {
    let memory = memory_with_chat("chat_t");
    let client = ScriptedClient::new(vec![reply(&fenced("hello_world()"), 1, 1), reply(&fenced("suspend()"), 1, 1)]);
    run_agent(&memory, &client, &mut Router::task(), "chat_t", plain_options(10, CancellationToken::new()), "go")
        .await
        .unwrap();
    let requests = client.requests.lock().unwrap();
    let tail: Vec<&str> = requests[1].iter().rev().take(3).map(|m| m["content"].as_str().unwrap()).collect();
    assert_eq!(tail, vec!["hello_world: Hello, World!", fenced("hello_world()").as_str(), "go"]);
}
