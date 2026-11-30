//! Shared setup for the R-n tests: a pinned clock, fresh stores, trees built from a
//! description, and whole-table snapshots.

pub mod server;

use std::cell::Cell;
use std::collections::HashMap;
use std::path::PathBuf;

use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use faihelpers::chat::create_chat_session;
use faihelpers::clock::iso_from_millis;
use faihelpers::{
    execute_response, Call, Clock, CommandResult, Context, Execution, FocusRegistry, Memory, ModelClient, ModelError,
    ModelReply, Node, Placement, Router, RunOptions, Store, Usage, Workspace,
};
use tokio_util::sync::CancellationToken;
use rusqlite::types::Value;
use rusqlite::Connection;

/// 2026-12-03T00:00:00.000Z; each reading of the clock moves it one millisecond on.
/// The text of the shipped root prompt.
pub const SHIPPED_ROOT_PROMPT: &str = "# Whoami\nYou are a fai agent who can chat and do things.\n";

pub const CLOCK_START_MS: i64 = 1_796_256_000_000;

pub struct StepClock {
    millis: Cell<i64>,
}

impl Clock for StepClock {
    fn now(&self) -> String {
        let now = self.millis.get();
        self.millis.set(now + 1);
        iso_from_millis(now)
    }
}

pub fn step_clock() -> Box<StepClock> {
    Box::new(StepClock { millis: Cell::new(CLOCK_START_MS) })
}

pub fn memory_store() -> Store {
    Store::open_in_memory(step_clock()).expect("open in-memory store")
}

/// A fresh database file under Cargo's test temp dir, plus a second raw connection to it
/// for arranging states the store's own operations cannot reach.
pub fn file_store(name: &str) -> (Store, Connection, PathBuf) {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}.sqlite"));
    for suffix in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
    }
    let store = Store::open(&path, step_clock()).expect("open file store");
    let raw = Connection::open(&path).expect("open raw connection");
    (store, raw, path)
}

pub fn root_context() -> Context {
    Context::new("root", "purpose", "document")
}

pub fn note_context() -> Context {
    Context::new("note", "", "")
}

/// A docmem with the given root id.
pub fn docmem(store: &mut Store, root_id: &str) -> Node {
    store.create_root(root_id, &root_context()).expect("create root")
}

pub fn append(store: &mut Store, parent_id: &str, text: &str) -> Node {
    store
        .create_node(Placement::AppendChild, parent_id, text, &note_context())
        .expect("append child")
}

pub fn child_ids(store: &Store, parent_id: &str) -> Vec<String> {
    store.children(parent_id).expect("children").into_iter().map(|n| n.id).collect()
}

pub fn node_count(raw: &Connection) -> i64 {
    raw.query_row("SELECT COUNT(*) FROM nodes", [], |r| r.get(0)).expect("count")
}

/// The ids of a tree built by build_tree, by the text of each node.
pub struct Tree {
    pub root: String,
    ids: HashMap<String, String>,
}

impl Tree {
    pub fn id(&self, text: &str) -> String {
        self.ids.get(text).unwrap_or_else(|| panic!("no node with text {text:?}")).clone()
    }

    /// The text (or name) the node with this id was built from.
    pub fn name_of(&self, id: &str) -> Option<String> {
        self.ids.iter().find(|(_, v)| v.as_str() == id).map(|(k, _)| k.clone())
    }
}

/// Creates a docmem from an indented description: one node per line, two spaces of
/// indent per level below the root, the line's text as the node's text (texts must be
/// unique). A line may end with ` :: type:name:value` to give the node that context;
/// otherwise it gets note_context().
pub fn build_tree(store: &mut Store, root_id: &str, description: &str) -> Tree {
    docmem(store, root_id);
    let mut ids = HashMap::new();
    let mut parents = vec![root_id.to_string()];
    for line in description.lines().filter(|l| !l.trim().is_empty()) {
        let indent = line.len() - line.trim_start().len();
        assert_eq!(indent % 2, 0, "odd indent in {line:?}");
        parents.truncate(indent / 2 + 1);
        let (text, context) = match line.trim().split_once(" :: ") {
            Some((text, context)) => {
                let parts: Vec<&str> = context.splitn(3, ':').collect();
                (text, Context::new(parts[0], parts[1], parts[2]))
            }
            None => (line.trim(), note_context()),
        };
        let parent = parents.last().expect("a parent at this depth").clone();
        let node = store.create_node(Placement::AppendChild, &parent, text, &context).expect("build node");
        assert!(ids.insert(text.to_string(), node.id.clone()).is_none(), "duplicate text {text:?}");
        parents.push(node.id);
    }
    Tree { root: root_id.to_string(), ids }
}

pub fn texts(nodes: &[Node]) -> Vec<String> {
    nodes.iter().map(|n| n.text.clone()).collect()
}

/// Every row of the nodes table, every column, by id: equal snapshots mean an unchanged store.
pub fn snapshot(raw: &Connection) -> Vec<Vec<Value>> {
    let mut stmt = raw.prepare("SELECT * FROM nodes ORDER BY id").expect("prepare snapshot");
    let columns = stmt.column_count();
    let rows = stmt
        .query_map([], |row| (0..columns).map(|i| row.get::<_, Value>(i)).collect())
        .expect("query snapshot");
    rows.collect::<rusqlite::Result<Vec<Vec<Value>>>>().expect("read snapshot")
}

/// Makes the gap between two adjacent siblings too small to place a node in.
pub fn squeeze_gap(raw: &Connection, lower_id: &str, upper_id: &str) {
    let upper = f64::from_bits(1.0f64.to_bits() + 1);
    raw.execute("UPDATE nodes SET order_value = 1.0 WHERE id = ?1", [lower_id]).unwrap();
    raw.execute("UPDATE nodes SET order_value = ?1 WHERE id = ?2", rusqlite::params![upper, upper_id]).unwrap();
}

/// Makes the database refuse, partway through an operation, the row change the condition names.
pub fn refuse(raw: &Connection, event: &str, condition: &str) {
    raw.execute_batch(&format!(
        "CREATE TRIGGER refuse_boom BEFORE {event} ON nodes WHEN {condition} \
         BEGIN SELECT RAISE(ABORT, 'forced failure'); END;"
    ))
    .unwrap();
}

/// A store and focus registry for the agent command layer.
pub struct Bench {
    pub store: Store,
    pub focus: FocusRegistry,
}

impl Bench {
    pub fn new() -> Bench {
        Bench { store: memory_store(), focus: FocusRegistry::new() }
    }

    /// One call through the router, outside any response's validation.
    pub fn run(&mut self, router: &mut Router, name: &str, args: &[&str]) -> CommandResult {
        let mut workspace = Workspace { store: &mut self.store, focus: &mut self.focus };
        router.run(&mut workspace, &Call::new(name, args))
    }

    /// A whole model response, validated then executed, never cancelled.
    pub fn respond(&mut self, router: &mut Router, response: &str) -> Execution {
        let mut workspace = Workspace { store: &mut self.store, focus: &mut self.focus };
        execute_response(response, router, &mut workspace, &|| false)
    }
}

/// A response holding one closed pytool block.
pub fn fenced(block: &str) -> String {
    format!("```pytool\n{block}\n```")
}

/// The text of a replied execution; panics on any other outcome.
pub fn reply_text(execution: Execution) -> String {
    match execution {
        Execution::Replied(reply) => reply.text,
        other => panic!("expected a reply, got {other:?}"),
    }
}

// ─── Agent runs ─────────────────────────────────────────────────────────────

pub fn usage(prompt_tokens: u64, completion_tokens: u64) -> Usage {
    Usage { prompt_tokens, completion_tokens }
}

/// One scripted answer to a model call.
pub enum Step {
    Reply(String, Usage),
    Fail(ModelError),
    /// Never answers, as a call in flight that only a cancel ends.
    Hang,
    /// Cancels the token, then answers.
    CancelThenReply(CancellationToken, String),
    /// Does something while the call is in flight, then answers.
    Act(Box<dyn FnOnce() + Send>, String, Usage),
    /// Answers once the gate is opened (Notify::notify_one, before or during the call).
    Gate(Arc<tokio::sync::Notify>, String, Usage),
}

/// A step that answers once the gate is opened.
pub fn gated(gate: &Arc<tokio::sync::Notify>, content: &str, prompt_tokens: u64, completion_tokens: u64) -> Step {
    Step::Gate(gate.clone(), content.to_string(), usage(prompt_tokens, completion_tokens))
}

/// A step that acts while the call is in flight, then replies.
pub fn act(action: impl FnOnce() + Send + 'static, content: &str, prompt_tokens: u64, completion_tokens: u64) -> Step {
    Step::Act(Box::new(action), content.to_string(), usage(prompt_tokens, completion_tokens))
}

pub fn reply(content: &str, prompt_tokens: u64, completion_tokens: u64) -> Step {
    Step::Reply(content.to_string(), usage(prompt_tokens, completion_tokens))
}

/// A model client that answers from a script and keeps every message list it was sent.
pub struct ScriptedClient {
    steps: Mutex<VecDeque<Step>>,
    pub requests: Mutex<Vec<Vec<serde_json::Value>>>,
    in_flight: AtomicUsize,
    max_in_flight: AtomicUsize,
}

impl ScriptedClient {
    pub fn new(steps: Vec<Step>) -> ScriptedClient {
        ScriptedClient {
            steps: Mutex::new(steps.into()),
            requests: Mutex::new(Vec::new()),
            in_flight: AtomicUsize::new(0),
            max_in_flight: AtomicUsize::new(0),
        }
    }

    pub fn calls(&self) -> usize {
        self.requests.lock().unwrap().len()
    }

    /// Adds a step at the end of the script.
    pub fn push(&self, step: Step) {
        self.steps.lock().unwrap().push_back(step);
    }

    /// Calls that have started and not yet answered, and the most there ever were at once.
    pub fn overlap(&self) -> (usize, usize) {
        (self.in_flight.load(Ordering::SeqCst), self.max_in_flight.load(Ordering::SeqCst))
    }
}

impl ModelClient for ScriptedClient {
    async fn chat(&self, messages: &[serde_json::Value]) -> Result<ModelReply, ModelError> {
        self.requests.lock().unwrap().push(messages.to_vec());
        let step = self.steps.lock().unwrap().pop_front().expect("the script ran out of steps");
        let now = self.in_flight.fetch_add(1, Ordering::SeqCst) + 1;
        self.max_in_flight.fetch_max(now, Ordering::SeqCst);
        let answer = self.answer(step).await;
        self.in_flight.fetch_sub(1, Ordering::SeqCst);
        answer
    }
}

impl ScriptedClient {
    async fn answer(&self, step: Step) -> Result<ModelReply, ModelError> {
        match step {
            Step::Reply(content, usage) => Ok(ModelReply { content, usage }),
            Step::Fail(error) => Err(error),
            Step::Hang => std::future::pending().await,
            Step::CancelThenReply(token, content) => {
                token.cancel();
                Ok(ModelReply { content, usage: usage(0, 0) })
            }
            Step::Act(action, content, usage) => {
                action();
                Ok(ModelReply { content, usage })
            }
            Step::Gate(gate, content, usage) => {
                gate.notified().await;
                Ok(ModelReply { content, usage })
            }
        }
    }
}

/// A store holding one empty chat docmem with the given id.
pub fn memory_with_chat(chat_id: &str) -> Mutex<Memory> {
    let mut store = memory_store();
    create_chat_session(&mut store, chat_id).expect("create chat");
    Mutex::new(Memory::new(store))
}

/// A run with no token limit, no nudge, no read-set and no lens.
pub fn plain_options(max_depth: usize, cancel: CancellationToken) -> RunOptions {
    RunOptions {
        summary_line: "test run".to_string(),
        max_depth,
        token_limit: None,
        cancel,
        nudge: None,
        read_set: None,
        lens: None,
        on_created: None,
        on_turn: None,
    }
}

/// The chat's children as (context type, role, text).
pub fn transcript(memory: &Mutex<Memory>, chat_id: &str) -> Vec<(String, String, String)> {
    let memory = memory.lock().unwrap();
    memory
        .store
        .children(chat_id)
        .expect("chat children")
        .into_iter()
        .map(|n| (n.context_type, n.context_value, n.text))
        .collect()
}

/// The chat's message roles and texts, in order.
pub fn messages(memory: &Mutex<Memory>, chat_id: &str) -> Vec<(String, String)> {
    transcript(memory, chat_id).into_iter().map(|(_, role, text)| (role, text)).collect()
}

// ─── The OpenRouter client over a scripted transport ────────────────────────

/// A transport that answers from a script and keeps every request body it was sent.
pub struct ScriptedTransport {
    replies: Mutex<VecDeque<Result<faihelpers::openrouter::HttpReply, ModelError>>>,
    pub bodies: Mutex<Vec<serde_json::Value>>,
}

impl ScriptedTransport {
    pub fn new(replies: Vec<Result<faihelpers::openrouter::HttpReply, ModelError>>) -> ScriptedTransport {
        ScriptedTransport { replies: Mutex::new(replies.into()), bodies: Mutex::new(Vec::new()) }
    }
}

impl faihelpers::openrouter::Transport for ScriptedTransport {
    async fn post(&self, body: &serde_json::Value) -> Result<faihelpers::openrouter::HttpReply, ModelError> {
        self.bodies.lock().unwrap().push(body.clone());
        self.replies.lock().unwrap().pop_front().expect("the transport script ran out")
    }
}

pub fn http(status: u16, status_text: &str, body: serde_json::Value) -> Result<faihelpers::openrouter::HttpReply, ModelError> {
    Ok(faihelpers::openrouter::HttpReply { status, status_text: status_text.to_string(), body: body.to_string() })
}

/// A 200 reply with one choice holding the content, and the usage.
pub fn completion(content: &str, prompt_tokens: u64, completion_tokens: u64) -> Result<faihelpers::openrouter::HttpReply, ModelError> {
    http(
        200,
        "OK",
        serde_json::json!({
            "choices": [{ "message": { "role": "assistant", "content": content }, "finish_reason": "stop" }],
            "usage": { "prompt_tokens": prompt_tokens, "completion_tokens": completion_tokens },
        }),
    )
}

/// Retry waits that return at once, recorded by the notice callback instead.
pub fn instant_retry(delays: &[u64]) -> faihelpers::model::Retry {
    faihelpers::model::Retry {
        delays: delays.iter().map(|&s| std::time::Duration::from_secs(s)).collect(),
        sleep: std::sync::Arc::new(|_| Box::pin(async {})),
    }
}

/// Every retry notice, as its text.
pub type Notices = std::sync::Arc<Mutex<Vec<String>>>;

pub fn notice_recorder() -> (Notices, faihelpers::model::RetryNoticeFn) {
    let notices: Notices = std::sync::Arc::new(Mutex::new(Vec::new()));
    let sink = notices.clone();
    let notice: faihelpers::model::RetryNoticeFn =
        std::sync::Arc::new(move |error, delay| sink.lock().unwrap().push(faihelpers::model::retry_notice(error, delay)));
    (notices, notice)
}

/// A client over the scripted transport with instant waits on the given delays.
pub fn scripted_openrouter(
    replies: Vec<Result<faihelpers::openrouter::HttpReply, ModelError>>,
    delays: &[u64],
) -> (faihelpers::openrouter::OpenRouterClient<ScriptedTransport>, Notices) {
    let (notices, notice) = notice_recorder();
    let client = faihelpers::openrouter::OpenRouterClient::new(
        ScriptedTransport::new(replies),
        "test/model",
        instant_retry(delays),
        notice,
        CancellationToken::new(),
    );
    (client, notices)
}


// ─── The task harness ───────────────────────────────────────────────────────

/// A model client that answers from a shared script.
pub struct SharedScript(pub Arc<ScriptedClient>);

impl ModelClient for SharedScript {
    async fn chat(&self, messages: &[serde_json::Value]) -> Result<ModelReply, ModelError> {
        self.0.chat(messages).await
    }
}

/// A model source over one shared script, recording the model each client was made for.
pub struct ScriptedSource {
    pub client: Arc<ScriptedClient>,
    pub models: Arc<Mutex<Vec<String>>>,
    pub has_key: bool,
    /// The retry notice callback of each client made.
    pub notices: Arc<Mutex<Vec<faihelpers::model::RetryNoticeFn>>>,
}

impl faihelpers::ModelSource for ScriptedSource {
    type Client = SharedScript;

    fn check(&self) -> Result<(), String> {
        if self.has_key { Ok(()) } else { Err("OPENROUTER_API_KEY is not set".to_string()) }
    }

    fn client(
        &self,
        model: &str,
        notice: faihelpers::model::RetryNoticeFn,
        _cancel: CancellationToken,
    ) -> Result<SharedScript, String> {
        self.notices.lock().unwrap().push(notice);
        self.models.lock().unwrap().push(model.to_string());
        Ok(SharedScript(self.client.clone()))
    }
}

/// Creates a task docmem: one node per line, two spaces of indent per level. A line
/// "{block} Name" gives the text "{block}\nName"; a plain line is the text itself. The
/// node is found by Name. A line may end with " :: type:name:value"; otherwise it is a task.
pub fn build_tasks(store: &mut Store, root_id: &str, description: &str) -> Tree {
    store.create_root(root_id, &Context::new("task_list", root_id, "2026-12-03T00:00:00.000Z")).expect("create task root");
    let mut ids = HashMap::new();
    let mut parents = vec![root_id.to_string()];
    for line in description.lines().filter(|l| !l.trim().is_empty()) {
        let indent = line.len() - line.trim_start().len();
        parents.truncate(indent / 2 + 1);
        let (body, context) = match line.trim().split_once(" :: ") {
            Some((body, context)) => {
                let parts: Vec<&str> = context.splitn(3, ':').collect();
                (body, Context::new(parts[0], parts[1], parts[2]))
            }
            None => (line.trim(), Context::new("task", "", "")),
        };
        let (name, text) = match body.strip_prefix('{').and_then(|b| b.split_once("} ")) {
            Some((block, name)) => (name, format!("{{{block}}}\n{name}")),
            None => (body, body.to_string()),
        };
        let parent = parents.last().expect("a parent at this depth").clone();
        let node = store.create_node(Placement::AppendChild, &parent, &text, &context).expect("build node");
        assert!(ids.insert(name.to_string(), node.id.clone()).is_none(), "duplicate name {name:?}");
        parents.push(node.id);
    }
    Tree { root: root_id.to_string(), ids }
}

/// A supervisor over a store, a scripted model and an event recorder.
pub struct Rig {
    pub memory: Arc<Mutex<Memory>>,
    pub supervisor: Arc<faihelpers::Supervisor<ScriptedSource>>,
    pub client: Arc<ScriptedClient>,
    pub models: Arc<Mutex<Vec<String>>>,
    pub events: Arc<Mutex<Vec<faihelpers::HarnessEvent>>>,
    pub notices: Arc<Mutex<Vec<faihelpers::model::RetryNoticeFn>>>,
}

pub fn rig(store: Store, steps: Vec<Step>) -> Rig {
    rig_with_key(store, steps, true)
}

pub fn rig_with_key(store: Store, steps: Vec<Step>, has_key: bool) -> Rig {
    let memory = Arc::new(Mutex::new(Memory::new(store)));
    let client = Arc::new(ScriptedClient::new(steps));
    let models = Arc::new(Mutex::new(Vec::new()));
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = events.clone();
    let reporter: faihelpers::Reporter = Arc::new(move |event| sink.lock().unwrap().push(event));
    let notices = Arc::new(Mutex::new(Vec::new()));
    let source = ScriptedSource { client: client.clone(), models: models.clone(), has_key, notices: notices.clone() };
    let supervisor = Arc::new(faihelpers::Supervisor::new(memory.clone(), source, step_clock(), reporter));
    Rig { memory, supervisor, client, models, events, notices }
}

impl Rig {
    /// Starts a session with model "test/model" and runs it to its end.
    pub async fn run(&self, root: &str, budget: Option<u64>) {
        let handle = self.supervisor.start(root, "test/model", budget).expect("start");
        handle.await.expect("the session task");
    }

    /// Yields until the script has received this many calls.
    pub async fn until_calls(&self, calls: usize) {
        while self.client.calls() < calls {
            tokio::task::yield_now().await;
        }
    }

    pub fn node(&self, id: &str) -> Node {
        self.memory.lock().unwrap().store.require(id).expect("node")
    }

    pub fn state(&self, id: &str) -> faihelpers::StateBlock {
        faihelpers::task_state::parse_task_state(&self.node(id).text).state
    }

    pub fn children(&self, id: &str) -> Vec<Node> {
        self.memory.lock().unwrap().store.children(id).expect("children")
    }

    /// The log lines, without their times.
    pub fn log(&self) -> Vec<String> {
        self.supervisor.log_lines().into_iter().map(|l| l.line).collect()
    }

    /// The texts of every user-role message in the request of the given call.
    pub fn request_texts(&self, call: usize) -> Vec<String> {
        self.client.requests.lock().unwrap()[call]
            .iter()
            .filter_map(|m| m["content"].as_str().map(str::to_string))
            .collect()
    }
}

/// The ledger keys and status of a block, as (key, value) pairs in a fixed order.
pub fn ledger(state: &faihelpers::StateBlock) -> Vec<(String, String)> {
    ["status", "attempts", "failures", "tokens_in", "tokens_out"]
        .iter()
        .map(|k| (k.to_string(), state.get(k).unwrap_or("-").to_string()))
        .collect()
}
