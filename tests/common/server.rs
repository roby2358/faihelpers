//! A live server on an ephemeral loopback port, with a scripted model source in place of
//! OpenRouter, and a WebSocket client that sorts replies from events.

use std::collections::VecDeque;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use faihelpers::server::{launch, Running, Server};
use faihelpers::{Node, Store};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

use super::{memory_store, step_clock, ScriptedClient, ScriptedSource, Step};

/// How long a test waits for a message that should come; reached only when a test fails.
pub const WAIT: Duration = Duration::from_secs(5);

/// A gate for a gated model step; notify_one opens it.
pub fn new_gate() -> Arc<tokio::sync::Notify> {
    Arc::new(tokio::sync::Notify::new())
}

/// A model response that finishes the task with the summary "done".
pub fn finish_done() -> String {
    super::fenced("finish(\"done\")")
}

pub fn web_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("web")
}

pub struct Live {
    pub addr: SocketAddr,
    pub server: Arc<Server<ScriptedSource>>,
    pub client: Arc<ScriptedClient>,
    /// The retry notice callback of each model client the server made, in order.
    pub notices: Arc<Mutex<Vec<faihelpers::model::RetryNoticeFn>>>,
    running: Running<ScriptedSource>,
}

/// A server over a fresh in-memory store, with a key, answering model calls from steps.
pub async fn live(steps: Vec<Step>) -> Live {
    live_on(memory_store(), steps, true).await
}

pub async fn live_on(store: Store, steps: Vec<Step>, has_key: bool) -> Live {
    let client = Arc::new(ScriptedClient::new(steps));
    let notices = Arc::new(Mutex::new(Vec::new()));
    let source = ScriptedSource { client: client.clone(), models: Arc::new(Mutex::new(Vec::new())), has_key, notices: notices.clone() };
    let running = launch(store, source, step_clock(), web_dir(), 0).await.expect("launch the server");
    Live { addr: running.addr, server: running.server.clone(), client, notices, running }
}

impl Live {
    pub async fn connect(&self) -> Ws {
        connect(self.addr).await
    }

    pub async fn connect_pair(&self) -> (Ws, Ws) {
        (self.connect().await, self.connect().await)
    }

    /// Every docmem as TOML: equal dumps mean the command changed nothing.
    pub fn dump(&self) -> String {
        self.server.memory().lock().unwrap().store.export_all_toml().expect("export all")
    }

    pub fn find(&self, id: &str) -> Option<Node> {
        self.server.memory().lock().unwrap().store.find(id).expect("find")
    }

    pub fn children(&self, id: &str) -> Vec<Node> {
        self.server.memory().lock().unwrap().store.children(id).expect("children")
    }

    /// Yields until the script has received this many model calls.
    pub async fn until_calls(&self, calls: usize) {
        within(async {
            while self.client.calls() < calls {
                tokio::task::yield_now().await;
            }
        })
        .await;
    }

    /// Yields until this many clients are connected.
    pub async fn until_clients(&self, count: usize) {
        within(async {
            while self.server.client_count() != count {
                tokio::task::yield_now().await;
            }
        })
        .await;
    }

    /// Sends the command and checks the reply is an error and every docmem is unchanged.
    pub async fn refused(&self, ws: &mut Ws, cmd: &str, args: Value) -> String {
        let before = self.dump();
        let error = ws.err(cmd, args).await;
        assert_eq!(self.dump(), before, "{cmd} refused but changed the store");
        error
    }

    pub async fn shutdown(self) {
        self.running.shutdown().await;
    }
}

/// A client of the server at addr.
pub async fn connect(addr: SocketAddr) -> Ws {
    let (socket, _) = tokio_tungstenite::connect_async(format!("ws://{addr}/ws")).await.expect("connect");
    Ws { socket, next_id: 0, events: VecDeque::new() }
}

/// Fails the test when the future does not finish within WAIT.
pub async fn within<T>(future: impl std::future::Future<Output = T>) -> T {
    tokio::time::timeout(WAIT, future).await.expect("timed out waiting")
}

pub struct Ws {
    socket: WebSocketStream<MaybeTlsStream<TcpStream>>,
    next_id: u64,
    /// Events read while waiting for something else, oldest first.
    events: VecDeque<Value>,
}

impl Ws {
    pub async fn send_text(&mut self, text: &str) {
        self.socket.send(Message::Text(text.to_string().into())).await.expect("send");
    }

    /// The next message from the server, as JSON.
    pub async fn next_message(&mut self) -> Value {
        loop {
            let message = within(self.socket.next()).await.expect("the socket closed").expect("read");
            if let Message::Text(text) = message {
                return serde_json::from_str(&text).expect("the server sends JSON");
            }
        }
    }

    /// The next reply, keeping any events that come before it.
    pub async fn next_reply(&mut self) -> Value {
        loop {
            let message = self.next_message().await;
            if message.get("event").is_some() {
                self.events.push_back(message);
                continue;
            }
            return message;
        }
    }

    /// Sends {id, cmd, args} and returns the whole reply, checking it carries the same id.
    pub async fn request(&mut self, cmd: &str, args: Value) -> Value {
        self.next_id += 1;
        let id = self.next_id;
        self.send_text(&json!({ "id": id, "cmd": cmd, "args": args }).to_string()).await;
        let reply = self.next_reply().await;
        assert_eq!(reply["id"], json!(id), "reply to {cmd} has another id: {reply}");
        reply
    }

    /// The result of a command that must succeed; the reply is exactly {id, ok, result}.
    pub async fn ok(&mut self, cmd: &str, args: Value) -> Value {
        let reply = self.request(cmd, args).await;
        assert_eq!(reply["ok"], json!(true), "{cmd} failed: {reply}");
        let keys: Vec<&String> = reply.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["id", "ok", "result"], "reply shape of {cmd}");
        reply["result"].clone()
    }

    /// The error of a command that must fail; the reply is exactly {id, ok: false, error}.
    pub async fn err(&mut self, cmd: &str, args: Value) -> String {
        let reply = self.request(cmd, args).await;
        assert_eq!(reply["ok"], json!(false), "{cmd} succeeded: {reply}");
        let keys: Vec<&String> = reply.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["id", "ok", "error"], "reply shape of {cmd}");
        reply["error"].as_str().expect("the error is text").to_string()
    }

    /// The first event with this name that matches, read or kept; earlier others stay kept.
    pub async fn event_where(&mut self, name: &str, matches: impl Fn(&Value) -> bool) -> Value {
        if let Some(i) = self.events.iter().position(|e| e["event"] == name && matches(e)) {
            return self.events.remove(i).expect("the position is in range");
        }
        loop {
            let message = self.next_message().await;
            if message["event"] == name && matches(&message) {
                return message;
            }
            self.events.push_back(message);
        }
    }

    pub async fn event(&mut self, name: &str) -> Value {
        self.event_where(name, |_| true).await
    }

    /// Takes every event kept so far.
    pub fn kept(&mut self) -> Vec<Value> {
        self.events.drain(..).collect()
    }

    pub async fn close(mut self) {
        self.socket.close(None).await.expect("close");
    }
}

/// The keys a node is sent with, in order; the hash is not among them.
pub const NODE_KEYS: [&str; 11] = [
    "id",
    "parent_id",
    "text",
    "order",
    "token_count",
    "created_at",
    "updated_at",
    "context_type",
    "context_name",
    "context_value",
    "readonly",
];

pub fn assert_node_shape(node: &Value) {
    let keys: Vec<&String> = node.as_object().expect("a node is an object").keys().collect();
    assert_eq!(keys, NODE_KEYS, "node shape");
}

/// The args of node.create for a note appended under the anchor.
pub fn note_args(anchor: &str, text: &str) -> Value {
    json!({ "mode": "append-child", "anchor": anchor, "context_type": "note", "context_name": "", "context_value": "", "text": text })
}

/// Sends a write whose event marks a point: once its roots_changed arrives, every event
/// from earlier writes has arrived too, since events go out in the order of the writes.
pub async fn mark(writer: &mut Ws, readers: &mut [&mut Ws], id: &str) {
    writer.ok("docmem.create", json!({ "id": id })).await;
    for reader in readers.iter_mut() {
        reader.event_where("docmem_changed", |e| e["root"] == id).await;
    }
}

/// A task docmem "work" holding one queued task per text, created over the socket.
pub async fn task_docmem(ws: &mut Ws, texts: &[&str]) -> Vec<String> {
    ws.ok("tasks.create", json!({ "id": "work" })).await;
    let mut ids = Vec::new();
    for text in texts {
        let task = ws.ok("tasks.add", json!({ "root": "work", "text": text, "lens": "" })).await;
        ids.push(task["id"].as_str().unwrap().to_string());
    }
    ids
}

pub fn start_args(root: &str) -> Value {
    json!({ "root": root, "model": "test/model", "budget": null })
}
