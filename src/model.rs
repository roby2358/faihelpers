//! The model client: what one model call returns, how a failed call is blamed, and the
//! retry of retryable failures on a fixed delay schedule.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;
use thiserror::Error;
use tokio_util::sync::CancellationToken;

/// Completion tokens per model call, hidden reasoning included.
pub const MAX_TOKENS: u32 = 32000;
pub const TEMPERATURE: f64 = 0.7;
/// Sent as the provider's reasoning switch.
pub const REASONING: bool = true;
/// Each HTTP request, body included, must finish within this.
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(300);
/// The waits before each repeat of a retryable failure.
pub const RETRY_DELAYS: [Duration; 4] =
    [Duration::from_secs(5), Duration::from_secs(20), Duration::from_secs(60), Duration::from_secs(180)];

/// The prefix of every model error text.
const API_ERROR: &str = "API Error: ";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Usage {
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
}

impl Usage {
    pub fn total(&self) -> u64 {
        self.prompt_tokens + self.completion_tokens
    }

    pub fn add(&mut self, other: Usage) {
        self.prompt_tokens += other.prompt_tokens;
        self.completion_tokens += other.completion_tokens;
    }
}

/// What one model call returns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelReply {
    pub content: String,
    pub usage: Usage,
}

/// Whose failure a model error is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blame {
    /// Network, provider or account: nothing about the request caused it.
    Service,
    /// This request was refused or could not complete.
    Request,
}

/// The blame of a failure and whether repeating it unchanged is worthwhile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Class {
    pub blame: Blame,
    pub retryable: bool,
}

pub const SERVICE_RETRYABLE: Class = Class { blame: Blame::Service, retryable: true };
pub const SERVICE_FATAL: Class = Class { blame: Blame::Service, retryable: false };
pub const REQUEST: Class = Class { blame: Blame::Request, retryable: false };

/// 401 (bad key) and 402 (no credit) need the user; 408, 429 and 5xx are worth repeating;
/// any other status, 403 moderation refusals included, belongs to the request.
pub fn classify_status(status: u16) -> Class {
    match status {
        401 | 402 => SERVICE_FATAL,
        408 | 429 => SERVICE_RETRYABLE,
        s if s >= 500 => SERVICE_RETRYABLE,
        _ => REQUEST,
    }
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum ModelError {
    /// A failed call with blame.
    #[error("{message}")]
    Api { message: String, class: Class },
    /// A reply that cannot be used: no blame, never retried.
    #[error("{message}")]
    Invalid { message: String },
    /// The cancel token fired while the call or a retry wait was in progress.
    #[error("Run aborted")]
    Cancelled,
}

impl ModelError {
    pub fn api(text: &str, class: Class) -> ModelError {
        ModelError::Api { message: format!("{API_ERROR}{text}"), class }
    }

    pub fn invalid(text: &str) -> ModelError {
        ModelError::Invalid { message: format!("{API_ERROR}{text}") }
    }

    pub fn network_failure(detail: &str) -> ModelError {
        ModelError::api(&format!("Network failure: {detail}"), SERVICE_RETRYABLE)
    }

    pub fn timed_out() -> ModelError {
        ModelError::api(&format!("Request timed out after {}s", REQUEST_TIMEOUT.as_secs()), REQUEST)
    }

    /// The blame of a failure; none for an invalid reply or a cancel.
    pub fn blame(&self) -> Option<Blame> {
        match self {
            ModelError::Api { class, .. } => Some(class.blame),
            _ => None,
        }
    }

    pub fn is_retryable(&self) -> bool {
        matches!(self, ModelError::Api { class, .. } if class.retryable)
    }
}

/// The text of the notice sent before a retry wait.
pub fn retry_notice(error: &ModelError, delay: Duration) -> String {
    format!("{error}; retrying in {}s", (delay.as_millis() + 500) / 1000)
}

/// One model call over a message list. Every test uses a scripted implementation.
pub trait ModelClient {
    fn chat(&self, messages: &[Value]) -> impl Future<Output = Result<ModelReply, ModelError>> + Send;
}

/// A pause of the given length; tests pass one that does not really wait.
pub type Sleep = Arc<dyn Fn(Duration) -> Pin<Box<dyn Future<Output = ()> + Send>> + Send + Sync>;

/// Called before each retry wait with the error that caused it and the wait.
pub type RetryNoticeFn = Arc<dyn Fn(&ModelError, Duration) + Send + Sync>;

/// Where the harness gets a model client for each task run.
pub trait ModelSource: Send + Sync + 'static {
    type Client: ModelClient + Send + Sync + 'static;

    /// Refuses a harness start when no client could be made, as when the key is unset.
    fn check(&self) -> Result<(), String>;

    /// A client for the model, sending its retry notices to notice and abandoning its
    /// waits when cancel fires.
    fn client(&self, model: &str, notice: RetryNoticeFn, cancel: CancellationToken) -> Result<Self::Client, String>;
}

/// The real pause.
pub fn tokio_sleep() -> Sleep {
    Arc::new(|delay| Box::pin(tokio::time::sleep(delay)))
}

/// The delay schedule and the pause that a client retries with.
#[derive(Clone)]
pub struct Retry {
    pub delays: Vec<Duration>,
    pub sleep: Sleep,
}

/// Runs attempt, repeating it after each delay while it fails retryably, with a notice
/// before each wait. What still fails after the last delay stands. A cancel during a
/// wait ends the call at once.
pub async fn with_retries<T, F, Fut>(
    mut attempt: F,
    retry: &Retry,
    notice: &RetryNoticeFn,
    cancel: &CancellationToken,
) -> Result<T, ModelError>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<T, ModelError>>,
{
    for &delay in &retry.delays {
        match attempt().await {
            Err(error) if error.is_retryable() => {
                notice(&error, delay);
                tokio::select! {
                    biased;
                    _ = cancel.cancelled() => return Err(ModelError::Cancelled),
                    _ = (retry.sleep)(delay) => {}
                }
            }
            outcome => return outcome,
        }
    }
    attempt().await
}
