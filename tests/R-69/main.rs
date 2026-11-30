//! R-69 Model request: the request body, content and usage from a reply, the one retry on
//! another provider after an empty stop, the validation errors, and zero usage when absent.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::model::{Blame, MAX_TOKENS, REASONING, TEMPERATURE};
use faihelpers::openrouter::request_body;
use faihelpers::{ModelClient, ModelError, ModelReply};
use serde_json::{json, Value};

fn messages() -> Vec<Value> {
    vec![json!({ "role": "user", "content": "Hi" })]
}

fn choice_reply(choice: Value, extra: Value) -> Result<faihelpers::openrouter::HttpReply, ModelError> {
    let mut body = json!({ "choices": [choice], "usage": { "prompt_tokens": 1, "completion_tokens": 2 } });
    for (k, v) in extra.as_object().unwrap() {
        body[k] = v.clone();
    }
    http(200, "OK", body)
}

fn empty_stop(provider: &str) -> Result<faihelpers::openrouter::HttpReply, ModelError> {
    choice_reply(
        json!({ "message": { "role": "assistant", "content": "" }, "finish_reason": "stop" }),
        json!({ "provider": provider }),
    )
}

fn error_text(error: ModelError) -> String {
    error.to_string()
}

#[test]
fn the_body_carries_the_model_messages_and_completion_settings() {
    let body = request_body("m/x", &messages(), &[]);
    assert_eq!(
        body,
        json!({
            "model": "m/x", "messages": messages(), "temperature": TEMPERATURE,
            "max_tokens": MAX_TOKENS, "reasoning": { "enabled": REASONING },
        })
    );
    assert_eq!(request_body("m/x", &messages(), &["P".to_string()])["provider"], json!({ "ignore": ["P"] }));
}

#[tokio::test]
async fn a_normal_reply_gives_content_and_usage() {
    let (client, _) = scripted_openrouter(vec![completion("Hello there", 11, 7)], &[]);
    let reply = client.chat(&messages()).await.unwrap();
    assert_eq!(reply, ModelReply { content: "Hello there".to_string(), usage: usage(11, 7) });
    let bodies = client_bodies(&client);
    assert_eq!(bodies.len(), 1);
    assert_eq!(bodies[0], request_body("test/model", &messages(), &[]));
}

fn client_bodies(client: &faihelpers::openrouter::OpenRouterClient<ScriptedTransport>) -> Vec<Value> {
    client.transport().bodies.lock().unwrap().clone()
}

#[tokio::test]
async fn an_empty_stop_is_asked_once_more_on_another_provider() {
    let (client, _) = scripted_openrouter(vec![empty_stop("Flaky"), completion("Second time", 5, 6)], &[]);
    let reply = client.chat(&messages()).await.unwrap();
    // Only the second reply's usage counts.
    assert_eq!(reply, ModelReply { content: "Second time".to_string(), usage: usage(5, 6) });
    let bodies = client_bodies(&client);
    assert_eq!(bodies[1]["provider"], json!({ "ignore": ["Flaky"] }));
}

#[tokio::test]
async fn two_empty_stops_are_an_empty_content_error() {
    let (client, _) = scripted_openrouter(vec![empty_stop("A"), empty_stop("B")], &[]);
    let error = client.chat(&messages()).await.unwrap_err();
    assert_eq!(
        error_text(error.clone()),
        "API Error: Empty message content (finish_reason=stop, native_finish_reason=none, message keys=[role, content])"
    );
    assert_eq!(error.blame(), None);
    assert_eq!(client_bodies(&client).len(), 2);
}

#[tokio::test]
async fn an_empty_stop_that_names_no_provider_is_not_asked_again() {
    let reply = choice_reply(json!({ "message": { "content": null }, "finish_reason": "stop" }), json!({}));
    let (client, _) = scripted_openrouter(vec![reply], &[]);
    let error = client.chat(&messages()).await.unwrap_err();
    assert!(error_text(error).starts_with("API Error: Empty message content (finish_reason=stop"));
    assert_eq!(client_bodies(&client).len(), 1);
}

#[tokio::test]
async fn no_choices_is_an_invalid_structure_error() {
    let (client, _) = scripted_openrouter(vec![http(200, "OK", json!({ "choices": [] }))], &[]);
    let error = client.chat(&messages()).await.unwrap_err();
    assert_eq!(error, ModelError::Invalid { message: "API Error: Invalid response structure - no choices array".to_string() });
}

#[tokio::test]
async fn an_error_inside_a_choice_is_a_provider_error() {
    let reply = choice_reply(json!({ "error": { "message": "upstream exploded" } }), json!({}));
    let (client, _) = scripted_openrouter(vec![reply], &[]);
    let error = client.chat(&messages()).await.unwrap_err();
    assert_eq!(error_text(error.clone()), "API Error: Provider error in response: upstream exploded");
    assert_eq!(error.blame(), Some(Blame::Service));
    assert!(error.is_retryable());
}

#[tokio::test]
async fn empty_content_with_reason_length_is_a_truncation_error() {
    let reply = choice_reply(json!({ "message": { "content": "" }, "finish_reason": "length" }), json!({}));
    let (client, _) = scripted_openrouter(vec![reply], &[]);
    let error = client.chat(&messages()).await.unwrap_err();
    assert_eq!(
        error_text(error),
        "API Error: Response truncated (finish_reason=length) - the model ran out of tokens before producing content, \
         likely spent on reasoning; increase maxTokens"
    );
}

#[tokio::test]
async fn empty_content_with_reasoning_says_so() {
    let choice = json!({
        "message": { "content": "", "reasoning": "thinking..." },
        "finish_reason": "error", "native_finish_reason": "MAX",
    });
    let (client, _) = scripted_openrouter(vec![choice_reply(choice, json!({}))], &[]);
    let error = client.chat(&messages()).await.unwrap_err();
    assert_eq!(
        error_text(error),
        "API Error: Model returned reasoning but no message content \
         (finish_reason=error, native_finish_reason=MAX, message keys=[content, reasoning])"
    );
}

#[tokio::test]
async fn a_reply_without_usage_counts_zero() {
    let body = json!({ "choices": [{ "message": { "content": "ok" }, "finish_reason": "stop" }] });
    let (client, _) = scripted_openrouter(vec![http(200, "OK", body)], &[]);
    let reply = client.chat(&messages()).await.unwrap();
    assert_eq!(reply, ModelReply { content: "ok".to_string(), usage: usage(0, 0) });
}

#[tokio::test]
async fn an_http_error_takes_the_body_message_else_the_status_line() {
    let (client, _) = scripted_openrouter(
        vec![
            http(400, "Bad Request", json!({ "error": { "message": "bad model id" } })),
            http(404, "Not Found", json!({ "message": "no such route" })),
            Ok(faihelpers::openrouter::HttpReply { status: 413, status_text: "Payload Too Large".to_string(), body: "<html>".to_string() }),
        ],
        &[],
    );
    assert_eq!(error_text(client.chat(&messages()).await.unwrap_err()), "API Error: bad model id");
    assert_eq!(error_text(client.chat(&messages()).await.unwrap_err()), "API Error: no such route");
    assert_eq!(error_text(client.chat(&messages()).await.unwrap_err()), "API Error: HTTP 413: Payload Too Large");
}

#[tokio::test]
async fn a_reply_that_is_not_json_is_an_error_without_blame() {
    let reply = Ok(faihelpers::openrouter::HttpReply { status: 200, status_text: "OK".to_string(), body: "not json".to_string() });
    let (client, _) = scripted_openrouter(vec![reply], &[5]);
    let error = client.chat(&messages()).await.unwrap_err();
    assert_eq!(error.blame(), None);
    assert!(error_text(error).starts_with("API Error: Response is not JSON: "));
}
