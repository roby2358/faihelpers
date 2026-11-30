//! R-72 Nudge: a tool-less reply is answered with the nudge message until the limit, then
//! the run ends as no_commands; native markup gets its own message; without a nudge the run
//! ends at once.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::agent_loop::{has_native_markup, task_nudge, NATIVE_MARKUP_MESSAGE, NUDGE_LIMIT, NUDGE_MESSAGE};
use faihelpers::*;
use tokio_util::sync::CancellationToken;

fn task_options() -> RunOptions {
    RunOptions {
        nudge: Some(Nudge { message: task_nudge, limit: NUDGE_LIMIT }),
        ..plain_options(20, CancellationToken::new())
    }
}

fn user_messages(memory: &std::sync::Mutex<Memory>) -> Vec<String> {
    messages(memory, "chat_t").into_iter().filter(|(role, _)| role == "user").map(|(_, text)| text).collect()
}

#[test]
fn the_two_messages_are_exact() {
    assert_eq!(
        NUDGE_MESSAGE,
        "$ System.turn()\n\nYour last response ran no commands. Act with a pytool block, or call suspend() or finish(summary)."
    );
    assert_eq!(
        NATIVE_MARKUP_MESSAGE,
        "$ System.turn()\n\nYour last response wrote native tool-call markup, which this system does not read. \
         Only fenced ```pytool blocks run. Rewrite the same calls inside a pytool fence."
    );
    assert_eq!(NUDGE_LIMIT, 3);
}

#[test]
fn native_markup_is_recognized_case_sensitively() {
    for markup in ["x <tool_call> y", "<function_calls>", "<invoke name=\"f\">", "<\u{FF5C}DSML\u{FF5C}invoke", "<\u{FF5C}\u{FF5C}DSML\u{FF5C}\u{FF5C}"] {
        assert!(has_native_markup(markup), "{markup}");
    }
    for plain in ["<TOOL_CALL>", "<invoke>", "<DSML>", "<\u{FF5C}dsml\u{FF5C}", "no markup"] {
        assert!(!has_native_markup(plain), "{plain}");
    }
}

#[tokio::test]
async fn one_tool_less_reply_is_nudged_and_the_run_goes_on() {
    let memory = memory_with_chat("chat_t");
    let client = ScriptedClient::new(vec![reply("thinking aloud", 1, 1), reply(&fenced("suspend()"), 1, 1)]);
    let result = run_agent(&memory, &client, &mut Router::task(), "chat_t", task_options(), "go").await.unwrap();
    assert_eq!(result.reason, Reason::Suspend);
    assert_eq!(user_messages(&memory)[1], NUDGE_MESSAGE);
}

#[tokio::test]
async fn a_reply_with_calls_resets_the_count() {
    let memory = memory_with_chat("chat_t");
    let steps = vec![
        reply("one", 1, 1),
        reply("two", 1, 1),
        reply(&fenced("hello_world()"), 1, 1),
        reply("three", 1, 1),
        reply("four", 1, 1),
        reply(&fenced("suspend()"), 1, 1),
    ];
    let client = ScriptedClient::new(steps);
    let result = run_agent(&memory, &client, &mut Router::task(), "chat_t", task_options(), "go").await.unwrap();
    assert_eq!(result.reason, Reason::Suspend);
    assert_eq!(user_messages(&memory).iter().filter(|m| *m == NUDGE_MESSAGE).count(), 4);
}

#[tokio::test]
async fn the_limit_of_tool_less_replies_ends_the_run_as_no_commands() {
    let memory = memory_with_chat("chat_t");
    let client = ScriptedClient::new((0..NUDGE_LIMIT).map(|i| reply(&format!("idle {i}"), 1, 1)).collect());
    let result = run_agent(&memory, &client, &mut Router::task(), "chat_t", task_options(), "go").await.unwrap();
    assert_eq!((result.reason, result.final_response.as_str()), (Reason::NoCommands, "idle 2"));
    assert_eq!(client.calls(), NUDGE_LIMIT);
    assert_eq!(user_messages(&memory).iter().filter(|m| *m == NUDGE_MESSAGE).count(), NUDGE_LIMIT - 1);
}

#[tokio::test]
async fn a_reply_with_native_markup_gets_the_markup_message() {
    let memory = memory_with_chat("chat_t");
    let client = ScriptedClient::new(vec![
        reply("<tool_call>{\"name\": \"suspend\"}</tool_call>", 1, 1),
        reply(&fenced("suspend()"), 1, 1),
    ]);
    run_agent(&memory, &client, &mut Router::task(), "chat_t", task_options(), "go").await.unwrap();
    assert_eq!(user_messages(&memory)[1], NATIVE_MARKUP_MESSAGE);
}

#[tokio::test]
async fn without_a_nudge_a_tool_less_reply_ends_the_run_at_once() {
    let memory = memory_with_chat("chat_t");
    let client = ScriptedClient::new(vec![reply("Just chatting.", 1, 1)]);
    let result =
        run_agent(&memory, &client, &mut Router::chat(), "chat_t", plain_options(20, CancellationToken::new()), "hi")
            .await
            .unwrap();
    assert_eq!((result.reason, client.calls()), (Reason::NoCommands, 1));
    assert_eq!(messages(&memory, "chat_t").len(), 2);
}
