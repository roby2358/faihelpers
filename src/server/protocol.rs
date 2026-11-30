//! The wire shapes: a client message {id, cmd, args}, its one reply, events {event, ...},
//! and a node as it is sent.

use serde_json::{json, Value};

use crate::agent_loop::RequestStats;
use crate::node::Node;
use crate::task_state::{instruction_text, parse_block, BlockParse};
use crate::supervisor::{HarnessState, HarnessStatus, LogLine};

/// A readable client message.
#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub id: Value,
    pub cmd: String,
    pub args: Value,
}

/// Reads a client message; an unreadable one gives the id to reply to (null when the id
/// itself could not be read) and the error.
pub fn parse_request(text: &str) -> Result<Request, (Value, String)> {
    let message: Value = serde_json::from_str(text).map_err(|e| (Value::Null, format!("malformed JSON: {e}")))?;
    let Value::Object(mut fields) = message else {
        return Err((Value::Null, "a message must be a JSON object {id, cmd, args}".to_string()));
    };
    let id = fields.remove("id").unwrap_or(Value::Null);
    let Some(Value::String(cmd)) = fields.remove("cmd") else {
        return Err((id, "cmd must be a string".to_string()));
    };
    let args = match fields.remove("args") {
        Some(args @ Value::Object(_)) => args,
        _ => return Err((id, "args must be an object".to_string())),
    };
    Ok(Request { id, cmd, args })
}

pub fn reply(id: Value, outcome: Result<Value, String>) -> String {
    let message = match outcome {
        Ok(result) => json!({ "id": id, "ok": true, "result": result }),
        Err(error) => json!({ "id": id, "ok": false, "error": error }),
    };
    message.to_string()
}

/// {id, parent_id, text, order, token_count, created_at, updated_at, context_type,
/// context_name, context_value, readonly}; the hash is not sent.
/// An error's text, as it goes into an error reply.
pub fn error_text(error: impl ToString) -> String {
    error.to_string()
}

pub fn node_json(node: &Node) -> Value {
    json!({
        "id": node.id,
        "parent_id": node.parent_id,
        "text": node.text,
        "order": node.order_value,
        "token_count": node.token_count,
        "created_at": node.created_at,
        "updated_at": node.updated_at,
        "context_type": node.context_type,
        "context_name": node.context_name,
        "context_value": node.context_value,
        "readonly": node.readonly as i64,
    })
}

/// A task node as it is sent, with state (the block's keys and values, in block order; empty
/// when the text has no readable block) and instruction (the text after the block).
pub fn task_node_json(node: &Node) -> Value {
    let mut sent = node_json(node);
    let state: serde_json::Map<String, Value> = match parse_block(&node.text) {
        BlockParse::Pairs(block) => block.pairs().iter().map(|(k, v)| (k.clone(), json!(v))).collect(),
        BlockParse::Missing | BlockParse::Malformed => serde_json::Map::new(),
    };
    sent["state"] = Value::Object(state);
    sent["instruction"] = json!(instruction_text(&node.text));
    sent
}

pub fn nodes_json(nodes: &[Node]) -> Value {
    Value::Array(nodes.iter().map(node_json).collect())
}

/// Where a retry wait comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Chat,
    Harness,
}

impl Source {
    fn name(self) -> &'static str {
        match self {
            Source::Chat => "chat",
            Source::Harness => "harness",
        }
    }
}

/// Everything broadcast to every client.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    DocmemChanged { root: String, node: Option<Node> },
    RootsChanged,
    Harness(HarnessStatus),
    Log(LogLine),
    ChatTurn { chat: String, role: String, text: String },
    /// stats: those of a model request about to be made; none, when queued, for the latest.
    ChatStatus { working: bool, stats: Option<RequestStats> },
    RetryWait { source: Source, message: String, delay_ms: u64 },
    /// A chat run ended with an error.
    ChatError { chat: String, message: String },
}

pub fn state_name(state: HarnessState) -> &'static str {
    match state {
        HarnessState::Started => "started",
        HarnessState::Stopped => "stopped",
    }
}

impl Event {
    pub fn to_json(&self) -> Value {
        match self {
            Event::DocmemChanged { root, node } => {
                json!({ "event": "docmem_changed", "root": root, "node": node.as_ref().map(node_json) })
            }
            Event::RootsChanged => json!({ "event": "roots_changed" }),
            Event::Harness(status) => json!({
                "event": "harness",
                "state": state_name(status.state),
                "root": status.root,
                "current": status.current,
                "budget": status.budget,
                "spent": status.spent,
            }),
            Event::Log(line) => json!({ "event": "log", "at": line.at, "line": line.line }),
            Event::ChatTurn { chat, role, text } => json!({ "event": "chat_turn", "chat": chat, "role": role, "text": text }),
            Event::ChatStatus { working, stats } => json!({
                "event": "chat_status",
                "working": working,
                "context_length": stats.map(|s| s.context_length),
                "max_tokens": stats.map(|s| s.max_tokens),
                "reasoning": stats.map(|s| s.reasoning),
            }),
            Event::ChatError { chat, message } => json!({ "event": "chat_error", "chat": chat, "message": message }),
            Event::RetryWait { source, message, delay_ms } => {
                json!({ "event": "retry_wait", "source": source.name(), "message": message, "delay_ms": delay_ms })
            }
        }
    }
}

pub fn stats_json(stats: Option<RequestStats>) -> Value {
    match stats {
        Some(s) => json!({ "context_length": s.context_length, "max_tokens": s.max_tokens, "reasoning": s.reasoning }),
        None => Value::Null,
    }
}
