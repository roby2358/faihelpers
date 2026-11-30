//! The agent loop: one run over one chat docmem, cycling model calls and command
//! execution until a terminator, a tool-less reply, a limit, a cancel or a failure.

use std::fmt;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};

use regex::Regex;
use thiserror::Error;
use tokio_util::sync::CancellationToken;

use crate::chat::{append_message, message_list, ChatView, Role};
use crate::commands::{Memory, Router, Terminate};
use crate::error::StoreError;
use crate::execute::{execute_response, Execution};
use crate::model::{ModelClient, ModelError, Usage, MAX_TOKENS, REASONING};

/// Turns per run.
pub const MAX_DEPTH: usize = 100;
/// Consecutive tool-less replies a task run answers before it ends.
pub const NUDGE_LIMIT: usize = 3;

pub const NUDGE_MESSAGE: &str = "$ System.turn()\n\nYour last response ran no commands. \
     Act with a pytool block, or call suspend() or finish(summary).";
pub const NATIVE_MARKUP_MESSAGE: &str = "$ System.turn()\n\nYour last response wrote native tool-call markup, \
     which this system does not read. Only fenced ```pytool blocks run. Rewrite the same calls inside a pytool fence.";

/// Native tool-call syntaxes small models fall back to instead of pytool fences.
static NATIVE_MARKUP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new("<\u{FF5C}+DSML\u{FF5C}+|<tool_call>|<function_calls>|<invoke ").expect("valid markup pattern")
});

pub fn has_native_markup(reply: &str) -> bool {
    NATIVE_MARKUP.is_match(reply)
}

/// The nudge a task run sends after a tool-less reply.
pub fn task_nudge(reply: &str) -> String {
    let message = if has_native_markup(reply) { NATIVE_MARKUP_MESSAGE } else { NUDGE_MESSAGE };
    message.to_string()
}

/// The reply to a tool-less response, sent until `limit` consecutive ones.
#[derive(Debug, Clone, Copy)]
pub struct Nudge {
    pub message: fn(&str) -> String,
    pub limit: usize,
}

/// Called under the memory lock when a docmem the worker created joins the running
/// read-set, with the created id.
#[derive(Clone)]
pub struct CreatedHook(pub Arc<CreatedFn>);

pub type CreatedFn = dyn Fn(&mut Memory, &str) -> Result<(), StoreError> + Send + Sync;

impl fmt::Debug for CreatedHook {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("CreatedHook")
    }
}

/// What a model call is about to be sent with: the summed length of the message contents
/// in UTF-16 code units, and the completion limit and reasoning switch of the request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RequestStats {
    pub context_length: usize,
    pub max_tokens: u32,
    pub reasoning: bool,
}

/// What a run reports as it goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TurnEvent {
    /// A message was recorded in the chat.
    Recorded { role: Role, text: String },
    /// A model call is about to be made.
    Request(RequestStats),
}

/// Told of each turn event, outside the memory lock. It must only forward (a channel send).
#[derive(Clone)]
pub struct TurnHook(pub Arc<dyn Fn(TurnEvent) + Send + Sync>);

impl fmt::Debug for TurnHook {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("TurnHook")
    }
}

/// Every option of a run; none has a default.
#[derive(Debug, Clone)]
pub struct RunOptions {
    /// Written to the chat root's text.
    pub summary_line: String,
    pub max_depth: usize,
    /// Tokens (prompt plus completion) the run may spend; none for no limit.
    pub token_limit: Option<u64>,
    /// Checked before each model call and each command; also abandons a call in flight.
    pub cancel: CancellationToken,
    pub nudge: Option<Nudge>,
    /// None: every non-chat docmem is shown.
    pub read_set: Option<Vec<String>>,
    /// A docmem shown as a system prompt.
    pub lens: Option<String>,
    /// Told of each docmem that joins the read-set; meaningful only with a read-set.
    pub on_created: Option<CreatedHook>,
    /// Told of each message recorded and each model request.
    pub on_turn: Option<TurnHook>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    Finish,
    Suspend,
    NoCommands,
    DepthLimit,
    Budget,
}

impl Reason {
    pub fn name(self) -> &'static str {
        match self {
            Reason::Finish => "finish",
            Reason::Suspend => "suspend",
            Reason::NoCommands => "no_commands",
            Reason::DepthLimit => "depth_limit",
            Reason::Budget => "budget",
        }
    }
}

impl From<Terminate> for Reason {
    fn from(terminate: Terminate) -> Reason {
        match terminate {
            Terminate::Suspend => Reason::Suspend,
            Terminate::Finish => Reason::Finish,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunResult {
    pub reason: Reason,
    pub summary: Option<String>,
    pub final_response: String,
    /// A command other than suspend or finish succeeded.
    pub work_done: bool,
    /// Summed over the run's model calls.
    pub usage: Usage,
}

#[derive(Debug, Error)]
pub enum RunError {
    #[error("Run aborted")]
    Cancelled,
    #[error(transparent)]
    Model(ModelError),
    #[error(transparent)]
    Store(#[from] StoreError),
}

impl From<ModelError> for RunError {
    fn from(error: ModelError) -> RunError {
        match error {
            ModelError::Cancelled => RunError::Cancelled,
            other => RunError::Model(other),
        }
    }
}

/// A run that ended with an error, and the usage it had spent by then.
#[derive(Debug)]
pub struct RunFailure {
    pub error: RunError,
    pub usage: Usage,
}

/// Runs the agent loop over an existing chat docmem. The lock on memory is held only
/// for store work between awaits, never across a model call.
pub async fn run_agent<C: ModelClient>(
    memory: &Mutex<Memory>,
    client: &C,
    router: &mut Router,
    chat_id: &str,
    options: RunOptions,
    initial_message: &str,
) -> Result<RunResult, RunFailure> {
    let view = ChatView { chat_id: chat_id.to_string(), read_set: options.read_set.clone(), lens: options.lens.clone() };
    let mut run = Run { memory, view, options, usage: Usage::default(), work_done: false };
    let outcome = run.turns(client, router, initial_message).await;
    outcome.map_err(|error| RunFailure { error, usage: run.usage })
}

struct Run<'a> {
    memory: &'a Mutex<Memory>,
    view: ChatView,
    options: RunOptions,
    usage: Usage,
    work_done: bool,
}

impl Run<'_> {
    async fn turns<C: ModelClient>(
        &mut self,
        client: &C,
        router: &mut Router,
        initial_message: &str,
    ) -> Result<RunResult, RunError> {
        self.write_summary_line()?;
        self.record(Role::User, initial_message)?;
        let mut final_response = String::new();
        let mut tool_less = 0;
        for _ in 0..self.options.max_depth {
            if self.options.cancel.is_cancelled() {
                return Err(RunError::Cancelled);
            }
            if self.options.token_limit.is_some_and(|limit| self.usage.total() >= limit) {
                return Ok(self.end(Reason::Budget, None, final_response));
            }
            final_response = self.call_model(client).await?;
            match self.execute(router, &final_response)? {
                Execution::Cancelled => return Err(RunError::Cancelled),
                Execution::ToolLess => {
                    tool_less += 1;
                    let Some(nudge) = self.options.nudge.filter(|n| tool_less < n.limit) else {
                        return Ok(self.end(Reason::NoCommands, None, final_response));
                    };
                    self.record(Role::User, &(nudge.message)(&final_response))?;
                }
                Execution::Replied(reply) => {
                    tool_less = 0;
                    self.work_done |= reply.work_done;
                    self.record(Role::User, &reply.text)?;
                    if let Some(terminate) = reply.terminate {
                        return Ok(self.end(terminate.into(), reply.summary, final_response));
                    }
                }
            }
        }
        Ok(self.end(Reason::DepthLimit, None, final_response))
    }

    fn end(&self, reason: Reason, summary: Option<String>, final_response: String) -> RunResult {
        RunResult { reason, summary, final_response, work_done: self.work_done, usage: self.usage }
    }

    fn lock(&self) -> MutexGuard<'_, Memory> {
        self.memory.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn write_summary_line(&self) -> Result<(), RunError> {
        let mut memory = self.lock();
        let root = memory.store.require(&self.view.chat_id)?;
        memory.store.update_content(&root, &self.options.summary_line)?;
        Ok(())
    }

    fn record(&self, role: Role, text: &str) -> Result<(), RunError> {
        append_message(&mut self.lock().store, &self.view.chat_id, role, text)?;
        self.tell(TurnEvent::Recorded { role, text: text.to_string() });
        Ok(())
    }

    fn tell(&self, event: TurnEvent) {
        if let Some(hook) = &self.options.on_turn {
            (hook.0)(event);
        }
    }

    /// Builds the message list, calls the model unless cancelled first, adds the usage,
    /// and records the reply.
    async fn call_model<C: ModelClient>(&mut self, client: &C) -> Result<String, RunError> {
        let messages = {
            let mut memory = self.lock();
            let memory = &mut *memory;
            message_list(&memory.store, &mut memory.focus, &self.view)?
        };
        let context_length = messages.iter().filter_map(|m| m["content"].as_str()).map(|c| c.encode_utf16().count()).sum();
        self.tell(TurnEvent::Request(RequestStats { context_length, max_tokens: MAX_TOKENS, reasoning: REASONING }));
        let reply = tokio::select! {
            biased;
            _ = self.options.cancel.cancelled() => return Err(RunError::Cancelled),
            reply = client.chat(&messages) => reply?,
        };
        self.usage.add(reply.usage);
        self.record(Role::Assistant, &reply.content)?;
        Ok(reply.content)
    }

    fn execute(&mut self, router: &mut Router, response: &str) -> Result<Execution, RunError> {
        let cancel = self.options.cancel.clone();
        let shared = self.memory;
        let mut memory = shared.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let execution = execute_response(response, router, &mut memory.workspace(), &|| cancel.is_cancelled());
        if let Execution::Replied(reply) = &execution {
            for id in &reply.created_roots {
                self.join_read_set(&mut memory, id)?;
            }
        }
        Ok(execution)
    }

    /// A docmem the worker created joins the running read-set at once, when it is not
    /// already there; the hook hears of it. Without a read-set every docmem is shown already.
    fn join_read_set(&mut self, memory: &mut Memory, id: &str) -> Result<(), RunError> {
        let Some(read_set) = self.view.read_set.as_mut() else {
            return Ok(());
        };
        if read_set.iter().any(|r| r == id) {
            return Ok(());
        }
        read_set.push(id.to_string());
        if let Some(hook) = &self.options.on_created {
            (hook.0)(memory, id)?;
        }
        Ok(())
    }
}
