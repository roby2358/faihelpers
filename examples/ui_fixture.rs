//! The service for the browser check: the library server on the given port over an
//! in-memory database, with a scripted model source in place of OpenRouter. Never touches
//! the network.
//!
//! The scripted model answers from the request it is sent:
//! - a task run (its first user message is the task invocation) finishes with "done";
//! - a chat message "hang" never answers, so only a stop ends the call;
//! - a chat message "retry" sends one retry notice, waits RETRY_PAUSE, then replies;
//! - any other chat message gets CHAT_REPLY, which has no commands and ends the run.
//!
//! Usage: cargo run --example ui_fixture -- <port>

use std::path::PathBuf;
use std::time::Duration;

use faihelpers::model::{ModelClient, ModelError, ModelReply, ModelSource, RetryNoticeFn, Usage};
use faihelpers::server;
use faihelpers::{Store, SystemClock};
use serde_json::Value;
use tokio_util::sync::CancellationToken;

const TASK_MARKER: &str = "$ System.task(";
const TASK_REPLY: &str = "```pytool\nfinish(\"done\")\n```";
const CHAT_REPLY: &str = "Hello from the fixture.";
const HANG_MESSAGE: &str = "hang";
const RETRY_MESSAGE: &str = "retry";
const RETRY_DELAY: Duration = Duration::from_secs(5);
const RETRY_PAUSE: Duration = Duration::from_secs(1);
const REPLY_USAGE: Usage = Usage { prompt_tokens: 10, completion_tokens: 5 };

/// The model's answer, chosen by what the request asks for.
enum Script {
    Reply(&'static str),
    Hang,
    RetryThenReply,
}

fn user_texts(messages: &[Value]) -> impl Iterator<Item = &str> {
    messages.iter().filter(|m| m["role"] == "user").filter_map(|m| m["content"].as_str())
}

fn script_for(messages: &[Value]) -> Script {
    if user_texts(messages).any(|text| text.starts_with(TASK_MARKER)) {
        return Script::Reply(TASK_REPLY);
    }
    match user_texts(messages).last().map(str::trim) {
        Some(HANG_MESSAGE) => Script::Hang,
        Some(RETRY_MESSAGE) => Script::RetryThenReply,
        _ => Script::Reply(CHAT_REPLY),
    }
}

struct FixtureClient {
    notice: RetryNoticeFn,
}

impl ModelClient for FixtureClient {
    async fn chat(&self, messages: &[Value]) -> Result<ModelReply, ModelError> {
        let content = match script_for(messages) {
            Script::Reply(content) => content,
            Script::Hang => std::future::pending().await,
            Script::RetryThenReply => {
                (self.notice)(&ModelError::network_failure("scripted failure"), RETRY_DELAY);
                tokio::time::sleep(RETRY_PAUSE).await;
                CHAT_REPLY
            }
        };
        Ok(ModelReply { content: content.to_string(), usage: REPLY_USAGE })
    }
}

struct FixtureSource;

impl ModelSource for FixtureSource {
    type Client = FixtureClient;

    fn check(&self) -> Result<(), String> {
        Ok(())
    }

    fn client(&self, _model: &str, notice: RetryNoticeFn, _cancel: CancellationToken) -> Result<FixtureClient, String> {
        Ok(FixtureClient { notice })
    }
}

#[tokio::main]
async fn main() {
    if let Err(message) = run().await {
        eprintln!("ui_fixture: {message}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), String> {
    let port_arg = std::env::args().nth(1).ok_or("usage: ui_fixture <port>")?;
    let port: u16 = port_arg.parse().map_err(|_| format!("not a port number: {port_arg}"))?;
    let store = Store::open_in_memory(Box::new(SystemClock)).map_err(|e| e.to_string())?;
    let web_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("web");
    let running = server::launch(store, FixtureSource, Box::new(SystemClock), web_dir, port).await?;
    println!("listening on http://{}", running.addr);
    tokio::signal::ctrl_c().await.map_err(|e| e.to_string())?;
    running.shutdown().await;
    Ok(())
}
