//! The user-facing chat: one chat docmem, replaced when a chat is started, and at most one
//! chat run at a time, which may go on beside a harness run.

use std::sync::Arc;

use serde_json::{json, Value};
use tokio_util::sync::CancellationToken;

use super::protocol::{error_text, stats_json, Event, Source};
use super::{lock, Server};
use crate::agent_loop::{run_agent, Reason, RunError, RunOptions, TurnEvent, TurnHook, MAX_DEPTH};
use crate::chat::{create_chat_session, is_chat};
use crate::commands::Router;
use crate::model::{retry_notice, ModelSource, RetryNoticeFn};

/// The id of the one user-facing chat docmem.
pub const CHAT_ID: &str = "chat_session";
/// The longest summary line a chat run writes to its chat root.
pub const CHAT_LABEL_LENGTH: usize = 80;
pub const CONTINUE_MESSAGE: &str = "Please continue.";

const CHAT_ACTIVE: &str = "a chat run is active";
const NO_CHAT: &str = "start a chat first";

/// The model of the started chat, and the cancel token of the active run.
pub struct ChatBoard {
    model: Option<String>,
    cancel: Option<CancellationToken>,
}

impl ChatBoard {
    pub fn new() -> ChatBoard {
        ChatBoard { model: None, cancel: None }
    }
}

/// The text when it has at most CHAT_LABEL_LENGTH characters, else its start and "...".
pub fn chat_label(text: &str) -> String {
    if text.chars().count() <= CHAT_LABEL_LENGTH {
        return text.to_string();
    }
    let start: String = text.chars().take(CHAT_LABEL_LENGTH - 3).collect();
    format!("{start}...")
}

impl<S: ModelSource> Server<S> {
    /// Creates the chat docmem, replacing the one there is.
    pub(super) fn chat_start(&self, model: &str) -> Result<Value, String> {
        self.supervisor.source().check()?;
        let model = model.trim();
        if model.is_empty() {
            return Err("a model is required".to_string());
        }
        let mut board = lock(&self.chat);
        if board.cancel.is_some() {
            return Err(CHAT_ACTIVE.to_string());
        }
        {
            let mut memory = self.lock_memory();
            let store = &mut memory.store;
            if let Some(existing) = store.find(CHAT_ID).map_err(error_text)? {
                if existing.parent_id.is_some() {
                    return Err(format!("{CHAT_ID} names a node that is not a root"));
                }
                store.delete_subtree(CHAT_ID).map_err(error_text)?;
            }
            create_chat_session(store, CHAT_ID).map_err(error_text)?;
        }
        board.model = Some(model.to_string());
        Ok(json!(CHAT_ID))
    }

    /// Accepts the message and starts a run on it; the run goes on after the reply.
    pub(super) fn chat_send(&self, text: &str) -> Result<Value, String> {
        let text = text.trim();
        if text.is_empty() {
            return Err("the message is empty".to_string());
        }
        let (model, cancel) = {
            let mut board = lock(&self.chat);
            let model = board.model.clone().ok_or(NO_CHAT)?;
            if board.cancel.is_some() {
                return Err(CHAT_ACTIVE.to_string());
            }
            let cancel = CancellationToken::new();
            board.cancel = Some(cancel.clone());
            (model, cancel)
        };
        if let Err(error) = self.begin_chat_run(&model, text, cancel) {
            lock(&self.chat).cancel = None;
            return Err(error);
        }
        Ok(Value::Null)
    }

    fn begin_chat_run(&self, model: &str, text: &str, cancel: CancellationToken) -> Result<(), String> {
        let has_chat = self.lock_memory().store.find(CHAT_ID).map_err(error_text)?.is_some_and(|n| is_chat(&n));
        if !has_chat {
            return Err(NO_CHAT.to_string());
        }
        let client = self.supervisor.source().client(model, self.chat_retry_notice(), cancel.clone())?;
        let options = RunOptions {
            summary_line: chat_label(text),
            max_depth: MAX_DEPTH,
            token_limit: None,
            cancel,
            nudge: None,
            read_set: None,
            lens: None,
            on_created: None,
            on_turn: Some(self.chat_turn_hook()),
        };
        self.emit(Event::ChatStatus { working: true, stats: None });
        let (memory, board, events) = (self.memory.clone(), self.chat.clone(), self.events.clone());
        let text = text.to_string();
        let run = tokio::spawn(async move {
            let run = run_agent(&memory, &client, &mut Router::chat(), CHAT_ID, options, &text).await;
            let failure = match run {
                Err(failure) if matches!(failure.error, RunError::Cancelled) => None,
                Err(failure) => Some(failure.error.to_string()),
                Ok(result) if result.reason == Reason::DepthLimit => Some(format!("the run reached the turn limit of {MAX_DEPTH} turns")),
                Ok(_) => None,
            };
            if let Some(message) = failure {
                let _ = events.send(Event::ChatError { chat: CHAT_ID.to_string(), message });
            }
            lock(&board).cancel = None;
            let _ = events.send(Event::ChatStatus { working: false, stats: None });
        });
        self.keep_run(run);
        Ok(())
    }

    pub(super) fn chat_continue(&self) -> Result<Value, String> {
        self.chat_send(CONTINUE_MESSAGE)
    }

    /// Cancels the active chat run and its model call in flight.
    pub(super) fn chat_stop(&self) -> Result<Value, String> {
        let cancel = lock(&self.chat).cancel.clone().ok_or("no chat run is active")?;
        cancel.cancel();
        Ok(Value::Null)
    }

    /// The chat's messages, role and text, in order; none before a chat is started.
    pub(super) fn chat_transcript(&self) -> Result<Value, String> {
        let memory = self.lock_memory();
        if memory.store.find(CHAT_ID).map_err(error_text)?.is_none() {
            return Ok(json!([]));
        }
        let children = memory.store.children(CHAT_ID).map_err(error_text)?;
        let messages: Vec<Value> = children
            .iter()
            .filter(|n| n.context_type == "message")
            .map(|n| json!({ "role": n.context_value, "text": n.text }))
            .collect();
        Ok(Value::Array(messages))
    }

    pub(super) fn chat_status(&self) -> Result<Value, String> {
        let board = lock(&self.chat);
        Ok(json!({
            "working": board.cancel.is_some(),
            "model": board.model,
            "last_request": stats_json(*lock(&self.last_request)),
        }))
    }

    /// Each recorded message as a chat turn, each model request as a working status.
    fn chat_turn_hook(&self) -> TurnHook {
        let events = self.events.clone();
        TurnHook(Arc::new(move |turn| {
            let event = match turn {
                TurnEvent::Recorded { role, text } => {
                    Event::ChatTurn { chat: CHAT_ID.to_string(), role: role.name().to_string(), text }
                }
                TurnEvent::Request(stats) => Event::ChatStatus { working: true, stats: Some(stats) },
            };
            let _ = events.send(event);
        }))
    }

    fn chat_retry_notice(&self) -> RetryNoticeFn {
        let events = self.events.clone();
        Arc::new(move |error, delay| {
            let message = retry_notice(error, delay);
            let _ = events.send(Event::RetryWait { source: Source::Chat, message, delay_ms: delay.as_millis() as u64 });
        })
    }
}

