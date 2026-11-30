//! The OpenRouter model client: request body, the empty-stop retry on another provider,
//! response validation, usage extraction, and retries of retryable failures.

use std::future::Future;

use serde_json::{json, Value};
use tokio_util::sync::CancellationToken;

use crate::model::{
    classify_status, tokio_sleep, with_retries, ModelClient, ModelError, ModelReply, ModelSource, Retry, RetryNoticeFn, Usage,
    MAX_TOKENS, REASONING, REQUEST_TIMEOUT, RETRY_DELAYS, SERVICE_RETRYABLE, TEMPERATURE,
};

pub const OPENROUTER_URL: &str = "https://openrouter.ai/api/v1/chat/completions";
pub const X_TITLE: &str = "FAI Helpers";

/// A completed HTTP exchange, whatever its status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpReply {
    pub status: u16,
    pub status_text: String,
    pub body: String,
}

/// Sends one request body; a transport failure is already a model error.
pub trait Transport {
    fn post(&self, body: &Value) -> impl Future<Output = Result<HttpReply, ModelError>> + Send;
}

/// The real transport: bearer authorization, the title header, REQUEST_TIMEOUT per request.
pub struct HttpTransport {
    client: reqwest::Client,
    api_key: String,
}

impl HttpTransport {
    pub fn new(api_key: &str) -> Result<HttpTransport, String> {
        let api_key = api_key.trim();
        if api_key.is_empty() {
            return Err("OpenRouter API key is required".to_string());
        }
        let client = reqwest::Client::builder().timeout(REQUEST_TIMEOUT).build().map_err(|e| e.to_string())?;
        Ok(HttpTransport { client, api_key: api_key.to_string() })
    }
}

fn transport_error(error: reqwest::Error) -> ModelError {
    if error.is_timeout() {
        return ModelError::timed_out();
    }
    ModelError::network_failure(&error.to_string())
}

impl Transport for HttpTransport {
    async fn post(&self, body: &Value) -> Result<HttpReply, ModelError> {
        let response = self
            .client
            .post(OPENROUTER_URL)
            .bearer_auth(&self.api_key)
            .header("X-Title", X_TITLE)
            .json(body)
            .send()
            .await
            .map_err(transport_error)?;
        let status = response.status();
        let body = response.text().await.map_err(transport_error)?;
        Ok(HttpReply {
            status: status.as_u16(),
            status_text: status.canonical_reason().unwrap_or("").to_string(),
            body,
        })
    }
}

/// The request body; provider.ignore only when there are providers to ignore.
pub fn request_body(model: &str, messages: &[Value], ignore_providers: &[String]) -> Value {
    let mut body = json!({
        "model": model,
        "messages": messages,
        "temperature": TEMPERATURE,
        "max_tokens": MAX_TOKENS,
        "reasoning": { "enabled": REASONING },
    });
    if !ignore_providers.is_empty() {
        body["provider"] = json!({ "ignore": ignore_providers });
    }
    body
}

pub struct OpenRouterClient<T> {
    transport: T,
    model: String,
    retry: Retry,
    notice: RetryNoticeFn,
    cancel: CancellationToken,
}

impl OpenRouterClient<HttpTransport> {
    /// The client a run uses: the real transport, RETRY_DELAYS and real waits.
    pub fn connect(
        api_key: &str,
        model: &str,
        notice: RetryNoticeFn,
        cancel: CancellationToken,
    ) -> Result<OpenRouterClient<HttpTransport>, String> {
        let retry = Retry { delays: RETRY_DELAYS.to_vec(), sleep: tokio_sleep() };
        Ok(OpenRouterClient::new(HttpTransport::new(api_key)?, model, retry, notice, cancel))
    }
}

/// The harness's model source for OpenRouter: one client per task run, over the key.
pub struct OpenRouterSource {
    api_key: Option<String>,
}

impl OpenRouterSource {
    pub fn new(api_key: Option<String>) -> OpenRouterSource {
        OpenRouterSource { api_key }
    }

    fn key(&self) -> Result<&str, String> {
        self.api_key
            .as_deref()
            .map(str::trim)
            .filter(|key| !key.is_empty())
            .ok_or_else(|| "OPENROUTER_API_KEY is not set".to_string())
    }
}

impl ModelSource for OpenRouterSource {
    type Client = OpenRouterClient<HttpTransport>;

    fn check(&self) -> Result<(), String> {
        self.key().map(|_| ())
    }

    fn client(&self, model: &str, notice: RetryNoticeFn, cancel: CancellationToken) -> Result<Self::Client, String> {
        OpenRouterClient::connect(self.key()?, model, notice, cancel)
    }
}

impl<T: Transport + Sync> OpenRouterClient<T> {
    pub fn new(
        transport: T,
        model: &str,
        retry: Retry,
        notice: RetryNoticeFn,
        cancel: CancellationToken,
    ) -> OpenRouterClient<T> {
        OpenRouterClient { transport, model: model.to_string(), retry, notice, cancel }
    }

    pub fn transport(&self) -> &T {
        &self.transport
    }

    /// One round trip; returns the parsed reply body.
    async fn request_once(&self, messages: &[Value], ignore_providers: &[String]) -> Result<Value, ModelError> {
        let reply = self.transport.post(&request_body(&self.model, messages, ignore_providers)).await?;
        if !(200..300).contains(&reply.status) {
            return Err(http_error(&reply));
        }
        serde_json::from_str(&reply.body).map_err(|e| ModelError::invalid(&format!("Response is not JSON: {e}")))
    }

    /// One validated completion, asked once more on another provider after an empty stop.
    async fn complete(&self, messages: &[Value]) -> Result<ModelReply, ModelError> {
        let mut data = self.request_once(messages, &[]).await?;
        if let Some(provider) = empty_stop_provider(&data) {
            eprintln!("warning: empty response from provider {provider}; retrying once on another provider");
            data = self.request_once(messages, &[provider]).await?;
        }
        let content = validate(&data)?;
        Ok(ModelReply { content, usage: usage(&data) })
    }
}

impl<T: Transport + Sync> ModelClient for OpenRouterClient<T> {
    async fn chat(&self, messages: &[Value]) -> Result<ModelReply, ModelError> {
        with_retries(|| self.complete(messages), &self.retry, &self.notice, &self.cancel).await
    }
}

fn non_empty_str(value: &Value) -> Option<&str> {
    value.as_str().filter(|s| !s.is_empty())
}

/// The body's error.message, else its message, else the status line; blamed by status.
fn http_error(reply: &HttpReply) -> ModelError {
    let data: Value = serde_json::from_str(&reply.body).unwrap_or(Value::Null);
    let message = non_empty_str(&data["error"]["message"])
        .or_else(|| non_empty_str(&data["message"]))
        .map(str::to_string)
        .unwrap_or_else(|| format!("HTTP {}: {}", reply.status, reply.status_text));
    ModelError::api(&message, classify_status(reply.status))
}

/// The provider to avoid when the reply completed with empty content and finish reason stop.
fn empty_stop_provider(data: &Value) -> Option<String> {
    let choice = data["choices"].get(0)?;
    let empty_stop = choice["error"].is_null()
        && non_empty_str(&choice["message"]["content"]).is_none()
        && choice["finish_reason"] == "stop";
    if !empty_stop {
        return None;
    }
    non_empty_str(&data["provider"]).map(str::to_string)
}

/// A value as a detail shows it: a string bare, nothing as "none", anything else as JSON.
fn detail_value(value: &Value) -> String {
    match value {
        Value::Null => "none".to_string(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// The content of the first choice, or the error the reply amounts to.
fn validate(data: &Value) -> Result<String, ModelError> {
    let Some(choice) = data["choices"].as_array().and_then(|c| c.first()) else {
        return Err(ModelError::invalid("Invalid response structure - no choices array"));
    };
    if !choice["error"].is_null() {
        let error = &choice["error"];
        let message = non_empty_str(&error["message"]).map(str::to_string).unwrap_or_else(|| error.to_string());
        return Err(ModelError::api(&format!("Provider error in response: {message}"), SERVICE_RETRYABLE));
    }
    let message = &choice["message"];
    if let Some(content) = non_empty_str(&message["content"]) {
        return Ok(content.to_string());
    }
    let keys: Vec<&str> = message.as_object().map(|m| m.keys().map(String::as_str).collect()).unwrap_or_default();
    let detail = format!(
        "finish_reason={}, native_finish_reason={}, message keys=[{}]",
        detail_value(&choice["finish_reason"]),
        detail_value(&choice["native_finish_reason"]),
        keys.join(", ")
    );
    if choice["finish_reason"] == "length" {
        return Err(ModelError::invalid(
            "Response truncated (finish_reason=length) - the model ran out of tokens before producing content, \
             likely spent on reasoning; increase maxTokens",
        ));
    }
    if is_truthy(&message["reasoning"]) {
        return Err(ModelError::invalid(&format!("Model returned reasoning but no message content ({detail})")));
    }
    Err(ModelError::invalid(&format!("Empty message content ({detail})")))
}

fn is_truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::String(s) => !s.is_empty(),
        Value::Number(n) => n.as_f64() != Some(0.0),
        _ => true,
    }
}

/// The reply's token counts; zero, with a warning, when it reports none.
fn usage(data: &Value) -> Usage {
    let usage = &data["usage"];
    if usage.is_null() {
        eprintln!("warning: response carries no usage; counting zero tokens");
        return Usage { prompt_tokens: 0, completion_tokens: 0 };
    }
    Usage {
        prompt_tokens: usage["prompt_tokens"].as_u64().unwrap_or(0),
        completion_tokens: usage["completion_tokens"].as_u64().unwrap_or(0),
    }
}
