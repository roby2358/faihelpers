//! R-70 Retry and blame: blame and retryability by failure class; retryable failures wait
//! on the delay schedule with a notice before each wait; the last error stands; a cancel
//! during a wait ends the call at once.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::*;
use faihelpers::model::{
    classify_status, retry_notice, with_retries, Blame, Class, Retry, RetryNoticeFn, REQUEST, RETRY_DELAYS,
    SERVICE_FATAL, SERVICE_RETRYABLE,
};
use faihelpers::{ModelClient, ModelError};
use serde_json::json;
use tokio_util::sync::CancellationToken;

fn retryable() -> ModelError {
    ModelError::api("503", SERVICE_RETRYABLE)
}

/// Runs with_retries over a script of outcomes, recording each wait the notice announces.
async fn retry_run(script: Vec<Result<&'static str, ModelError>>, delays: &[u64]) -> (Result<&'static str, ModelError>, usize, Vec<u64>) {
    let script = Mutex::new(std::collections::VecDeque::from(script));
    let attempts = Mutex::new(0);
    let waits = Arc::new(Mutex::new(Vec::new()));
    let sink = waits.clone();
    let notice: RetryNoticeFn = Arc::new(move |_, delay| sink.lock().unwrap().push(delay.as_secs()));
    let attempt = || {
        *attempts.lock().unwrap() += 1;
        let step = script.lock().unwrap().pop_front().unwrap();
        async move { step }
    };
    let outcome = with_retries(attempt, &instant_retry(delays), &notice, &CancellationToken::new()).await;
    let waits = waits.lock().unwrap().clone();
    let attempts = *attempts.lock().unwrap();
    (outcome, attempts, waits)
}

#[test]
fn statuses_408_429_and_5xx_are_retryable_service_failures() {
    for status in [408, 429, 500, 503] {
        assert_eq!(classify_status(status), SERVICE_RETRYABLE, "{status}");
    }
}

#[test]
fn statuses_401_and_402_are_service_failures_that_are_not_retried() {
    for status in [401, 402] {
        assert_eq!(classify_status(status), SERVICE_FATAL, "{status}");
    }
}

#[test]
fn other_4xx_belong_to_the_request() {
    for status in [400, 403, 404, 413] {
        assert_eq!(classify_status(status), REQUEST, "{status}");
    }
}

#[test]
fn a_network_failure_is_a_retryable_service_failure_and_a_timeout_belongs_to_the_request() {
    let network = ModelError::network_failure("connection reset");
    assert_eq!(network.to_string(), "API Error: Network failure: connection reset");
    assert_eq!((network.blame(), network.is_retryable()), (Some(Blame::Service), true));
    let timeout = ModelError::timed_out();
    assert_eq!(timeout.to_string(), "API Error: Request timed out after 300s");
    assert_eq!((timeout.blame(), timeout.is_retryable()), (Some(Blame::Request), false));
}

#[test]
fn the_classes_are_as_tabled() {
    assert_eq!(SERVICE_RETRYABLE, Class { blame: Blame::Service, retryable: true });
    assert_eq!(SERVICE_FATAL, Class { blame: Blame::Service, retryable: false });
    assert_eq!(REQUEST, Class { blame: Blame::Request, retryable: false });
}

#[test]
fn the_delay_schedule_is_5_20_60_180_seconds() {
    assert_eq!(RETRY_DELAYS.map(|d| d.as_secs()), [5, 20, 60, 180]);
}

#[tokio::test]
async fn a_first_success_makes_no_wait() {
    assert_eq!(retry_run(vec![Ok("ok")], &[10, 20]).await, (Ok("ok"), 1, vec![]));
}

#[tokio::test]
async fn retryable_failures_wait_on_the_schedule_then_succeed_on_the_third_try() {
    let script = vec![Err(retryable()), Err(retryable()), Ok("ok")];
    assert_eq!(retry_run(script, &[10, 20, 30]).await, (Ok("ok"), 3, vec![10, 20]));
}

#[tokio::test]
async fn failures_that_never_recover_leave_the_last_error_standing() {
    let last = ModelError::api("502", SERVICE_RETRYABLE);
    let script = vec![Err(retryable()), Err(retryable()), Err(last.clone())];
    assert_eq!(retry_run(script, &[10, 20]).await, (Err(last), 3, vec![10, 20]));
}

#[tokio::test]
async fn a_non_retryable_failure_stands_at_once() {
    let fatal = ModelError::api("401", SERVICE_FATAL);
    assert_eq!(retry_run(vec![Err(fatal.clone()), Ok("ok")], &[10, 20]).await, (Err(fatal), 1, vec![]));
    let invalid = ModelError::invalid("Empty message content");
    assert_eq!(retry_run(vec![Err(invalid.clone()), Ok("ok")], &[10, 20]).await, (Err(invalid), 1, vec![]));
}

#[tokio::test]
async fn the_client_sends_a_notice_before_each_wait() {
    let (client, notices) = scripted_openrouter(
        vec![
            http(503, "Service Unavailable", json!({ "error": { "message": "overloaded" } })),
            http(429, "Too Many Requests", json!({})),
            completion("finally", 1, 1),
        ],
        &[5, 20, 60, 180],
    );
    let reply = client.chat(&[json!({ "role": "user", "content": "Hi" })]).await.unwrap();
    assert_eq!(reply.content, "finally");
    assert_eq!(
        *notices.lock().unwrap(),
        vec![
            "API Error: overloaded; retrying in 5s".to_string(),
            "API Error: HTTP 429: Too Many Requests; retrying in 20s".to_string(),
        ]
    );
}

#[test]
fn the_notice_rounds_the_wait_to_whole_seconds() {
    assert_eq!(retry_notice(&retryable(), Duration::from_millis(2500)), "API Error: 503; retrying in 3s");
}

#[tokio::test]
async fn a_cancel_during_a_wait_ends_the_call_at_once() {
    let cancel = CancellationToken::new();
    // A wait that would never end by itself.
    let retry = Retry { delays: vec![Duration::from_secs(5)], sleep: Arc::new(|_| Box::pin(std::future::pending())) };
    let to_cancel = cancel.clone();
    let notice: RetryNoticeFn = Arc::new(move |_, _| to_cancel.cancel());
    let attempts = Mutex::new(0);
    let attempt = || {
        *attempts.lock().unwrap() += 1;
        async { Err::<(), _>(retryable()) }
    };
    assert_eq!(with_retries(attempt, &retry, &notice, &cancel).await, Err(ModelError::Cancelled));
    assert_eq!(*attempts.lock().unwrap(), 1);
}
