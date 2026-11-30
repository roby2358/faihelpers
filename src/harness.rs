//! The task harness: selects the next task of one task docmem, runs a worker on it, and
//! keeps the state-block ledger. One session runs as one async task, started and stopped
//! through the supervisor; it reports through the supervisor's outlet.

use std::sync::{Arc, Mutex, MutexGuard};

use tokio_util::sync::CancellationToken;

use crate::agent_loop::{run_agent, task_nudge, CreatedHook, Nudge, RunOptions, MAX_DEPTH, NUDGE_LIMIT};
use crate::chat::{create_chat_session, is_chat};
use crate::commands::{Memory, Router};
use crate::error::Result as StoreResult;
use crate::model::{retry_notice, ModelSource, RetryNoticeFn, Usage};
use crate::node::{generate_node_id, Context, Node};
use crate::store::Store;
use crate::supervisor::Outlet;
use crate::task_state::{
    apply_termination, parse_block, parse_task_state, write_state_block, BlockParse, Outcome, StateBlock, TaskState,
    BUDGET_LINE, COUNTER_KEYS, LEDGER_KEYS,
};

/// The context type of a task docmem's root.
pub const TASK_LIST_CONTEXT_TYPE: &str = "task_list";
/// The context type of a task node.
pub const TASK_CONTEXT_TYPE: &str = "task";

pub fn is_task(node: &Node) -> bool {
    node.context_type == TASK_CONTEXT_TYPE
}

pub fn is_task_docmem(root: &Node) -> bool {
    root.parent_id.is_none() && root.context_type == TASK_LIST_CONTEXT_TYPE
}

/// The first user message of a task run.
pub fn task_message(task_id: &str, chat_id: &str) -> String {
    format!(
        "$ System.task(\"{task_id}\", chat=\"{chat_id}\")\n\n\
         You are running task {task_id} in the task docmem shown in your context. \
         The task's text begins with a {{key=value}} state block, then your instruction. \
         Do the instruction yourself, then call finish(summary). \
         Every response must run commands or call suspend() or finish(). \
         Only if the instruction is genuinely too large for one run, create child task nodes \
         (context_type \"task\", text starting with {{status=queued}}) under your node and call suspend(); \
         they run next, then you run again once they are folded. \
         A child must do a part of your instruction, never restate it. \
         Tasks queued after yours run in order once you finish; do not recreate them. \
         To run later, move your node after a later sibling and call suspend()."
    )
}

// ─── Reading the tree ───────────────────────────────────────────────────────

/// Every visit of the task docmem in preorder, never descending into a summary.
fn task_walk(store: &Store, root: &str) -> StoreResult<Vec<crate::traverse::Visit>> {
    store.walk(root, &|node| !node.is_summary())
}

/// Queued or no status; or waiting with no child task.
fn is_eligible(node: &Node, children: &[Node]) -> bool {
    match parse_task_state(&node.text).state.get("status") {
        None | Some("queued") => true,
        Some("waiting") => !children.iter().any(is_task),
        Some(_) => false,
    }
}

/// The first eligible task in preorder, nothing beneath a summary.
pub fn next_task(store: &Store, root: &str) -> StoreResult<Option<Node>> {
    let visits = task_walk(store, root)?;
    Ok(visits.into_iter().find(|v| is_task(&v.node) && is_eligible(&v.node, &v.children)).map(|v| v.node))
}

/// The task root, then the read key of the task and of each ancestor up to the root,
/// duplicates removed with the first kept.
pub fn read_set_for(store: &Store, root: &str, task: &Node) -> StoreResult<Vec<String>> {
    let mut ids = vec![root.to_string()];
    let mut current = Some(task.clone());
    while let Some(node) = current {
        ids.extend(parse_task_state(&node.text).state.read_list());
        if node.id == root {
            break;
        }
        current = match &node.parent_id {
            Some(parent) => store.find(parent)?,
            None => None,
        };
    }
    let mut unique: Vec<String> = Vec::new();
    for id in ids {
        if !unique.contains(&id) {
            unique.push(id);
        }
    }
    Ok(unique)
}

/// Writes the block into the node's current text, stamping updated.
pub fn write_state(store: &mut Store, id: &str, state: &mut StateBlock) -> StoreResult<Node> {
    let node = store.require(id)?;
    state.set("updated", &store.now());
    store.update_content(&node, &write_state_block(&node.text, state))
}

/// The task root's block: only what is written there; no block reads as empty.
fn root_state(text: &str) -> TaskState {
    match parse_block(text) {
        BlockParse::Missing => TaskState { state: StateBlock::new(), malformed: false },
        _ => parse_task_state(text),
    }
}

fn malformed_line(id: &str) -> String {
    format!("warning: malformed state block on {id}; treating as empty")
}

/// The recorded chat when it is still a chat docmem; else a new one, recorded in the block.
fn resolve_chat(store: &mut Store, state: &mut StateBlock) -> StoreResult<String> {
    if let Some(existing) = state.get("chat") {
        if store.find(existing)?.is_some_and(|n| is_chat(&n)) {
            return Ok(existing.to_string());
        }
    }
    let chat_id = format!("chat_{}", generate_node_id());
    create_chat_session(store, &chat_id)?;
    state.set("chat", &chat_id);
    Ok(chat_id)
}

/// Appends the created id to the task root's read key.
fn record_on_root(store: &mut Store, root: &str, id: &str) -> StoreResult<bool> {
    let node = store.require(root)?;
    let TaskState { mut state, malformed } = root_state(&node.text);
    let mut read = state.read_list();
    if !read.iter().any(|r| r == id) {
        read.push(id.to_string());
    }
    state.set("read", &read.join(" "));
    write_state(store, root, &mut state)?;
    Ok(malformed)
}

// ─── A session ──────────────────────────────────────────────────────────────

/// What the harness holds about a run from its start to its termination.
struct RunStart {
    chat: String,
    /// The ledger keys as written when the run started.
    held: StateBlock,
    read_set: Vec<String>,
    model: String,
    lens: Option<String>,
    attempt: u64,
}

/// One started session over one task docmem. Model and budget are fixed for the session.
pub struct Harness<S: ModelSource> {
    pub(crate) root: String,
    pub(crate) model: String,
    pub(crate) budget: Option<u64>,
    pub(crate) memory: Arc<Mutex<Memory>>,
    pub(crate) source: Arc<S>,
    pub(crate) cancel: CancellationToken,
    pub(crate) outlet: Outlet,
}

impl<S: ModelSource> Harness<S> {
    /// Runs the session to its end, then marks the harness stopped.
    pub async fn run(self) {
        if let Err(error) = self.session().await {
            self.outlet.log(format!("harness error: {error}"));
        }
        self.outlet.stopped();
    }

    fn lock(&self) -> MutexGuard<'_, Memory> {
        self.memory.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    async fn session(&self) -> Result<(), String> {
        self.reset_stale_running()?;
        while !self.cancel.is_cancelled() {
            if self.budget.is_some_and(|budget| self.outlet.status().spent >= budget) {
                self.outlet.log(BUDGET_LINE.to_string());
                return Ok(());
            }
            let next = next_task(&self.lock().store, &self.root).map_err(|e| e.to_string())?;
            let Some(task) = next else {
                if !self.cancel.is_cancelled() {
                    self.outlet.log("no eligible task; stopped".to_string());
                }
                return Ok(());
            };
            let outcome = self.run_task(&task.id).await?;
            if let Some(line) = outcome.halt_line() {
                self.outlet.log(line);
                return Ok(());
            }
        }
        Ok(())
    }

    /// Every task left running by an earlier session becomes queued.
    fn reset_stale_running(&self) -> Result<(), String> {
        let mut lines = Vec::new();
        {
            let mut memory = self.lock();
            let tasks: Vec<Node> = task_walk(&memory.store, &self.root)
                .map_err(|e| e.to_string())?
                .into_iter()
                .map(|v| v.node)
                .filter(is_task)
                .collect();
            for node in tasks {
                let TaskState { mut state, malformed } = parse_task_state(&node.text);
                if malformed {
                    lines.push(malformed_line(&node.id));
                }
                if state.get("status") != Some("running") {
                    continue;
                }
                state.set("status", "queued");
                write_state(&mut memory.store, &node.id, &mut state).map_err(|e| e.to_string())?;
                lines.push(format!("reset stale running task {} to queued", node.id));
            }
        }
        if lines.is_empty() {
            return Ok(());
        }
        for line in lines {
            self.outlet.log(line);
        }
        self.outlet.tree_changed(&self.root);
        Ok(())
    }

    async fn run_task(&self, task_id: &str) -> Result<Outcome, String> {
        let (start, malformed) = self.begin_run(task_id)?;
        if malformed {
            self.outlet.log(malformed_line(task_id));
        }
        self.outlet.tree_changed(&self.root);
        self.outlet.update(|status| status.current = Some(task_id.to_string()));
        self.outlet.log(format!("running {task_id} (attempt {}, chat {})", start.attempt, start.chat));
        let (outcome, usage) = self.work(task_id, &start).await;
        self.outlet.update(|status| status.spent += usage.total());
        self.terminate(task_id, &outcome, &start.held, usage)?;
        self.outlet.update(|status| status.current = None);
        Ok(outcome)
    }

    /// Sets the counters, marks the task running, resolves its chat and writes the block.
    /// Also says whether the block was malformed, for the caller to log once the lock is released.
    fn begin_run(&self, task_id: &str) -> Result<(RunStart, bool), String> {
        let mut memory = self.lock();
        let store = &mut memory.store;
        let node = store.require(task_id).map_err(|e| e.to_string())?;
        let TaskState { mut state, malformed } = parse_task_state(&node.text);
        for key in COUNTER_KEYS {
            if !state.has(key) {
                state.set(key, "0");
            }
        }
        state.set("status", "running");
        let attempt = state.counter("attempts")? + 1;
        state.set("attempts", &attempt.to_string());
        let chat = resolve_chat(store, &mut state).map_err(|e| e.to_string())?;
        let written = write_state(store, task_id, &mut state).map_err(|e| e.to_string())?;
        let mut held = StateBlock::new();
        for key in LEDGER_KEYS {
            held.set(key, state.get(key).expect("every ledger key was just written"));
        }
        let start = RunStart {
            chat,
            held,
            read_set: read_set_for(store, &self.root, &written).map_err(|e| e.to_string())?,
            model: state.get("model").unwrap_or(&self.model).to_string(),
            lens: Some(written.context_name.clone()).filter(|lens| !lens.is_empty()),
            attempt,
        };
        Ok((start, malformed))
    }

    /// Runs the worker; a client that cannot be made is a service failure.
    async fn work(&self, task_id: &str, start: &RunStart) -> (Outcome, Usage) {
        let client = match self.source.client(&start.model, self.retry_notice(), self.cancel.clone()) {
            Ok(client) => client,
            Err(message) => return (Outcome::ServiceError { message }, Usage::default()),
        };
        let spent = self.outlet.status().spent;
        let options = RunOptions {
            summary_line: format!("task {task_id}"),
            max_depth: MAX_DEPTH,
            token_limit: self.budget.map(|budget| budget.saturating_sub(spent)),
            cancel: self.cancel.clone(),
            nudge: Some(Nudge { message: task_nudge, limit: NUDGE_LIMIT }),
            read_set: Some(start.read_set.clone()),
            lens: start.lens.clone(),
            on_created: Some(self.created_hook()),
        };
        let message = task_message(task_id, &start.chat);
        let run = run_agent(&self.memory, &client, &mut Router::task(), &start.chat, options, &message).await;
        let usage = match &run {
            Ok(result) => result.usage,
            Err(failure) => failure.usage,
        };
        (Outcome::of_run(&run), usage)
    }

    fn retry_notice(&self) -> RetryNoticeFn {
        let outlet = self.outlet.clone();
        Arc::new(move |error, delay| outlet.retry_wait(retry_notice(error, delay), delay))
    }

    /// A docmem the worker creates is recorded on the task root's read key.
    fn created_hook(&self) -> CreatedHook {
        let root = self.root.clone();
        let outlet = self.outlet.clone();
        CreatedHook(Arc::new(move |memory: &mut Memory, id: &str| {
            if record_on_root(&mut memory.store, &root, id)? {
                outlet.log(malformed_line(&root));
            }
            outlet.tree_changed(&root);
            Ok(())
        }))
    }

    /// Re-reads the task, restores a removed ledger, applies the termination table, records
    /// the tokens, writes the block and folds.
    fn terminate(&self, task_id: &str, outcome: &Outcome, held: &StateBlock, usage: Usage) -> Result<(), String> {
        let mut lines = Vec::new();
        let state = {
            let mut memory = self.lock();
            let store = &mut memory.store;
            let Some(node) = store.find(task_id).map_err(|e| e.to_string())? else {
                drop(memory);
                self.outlet.log(format!("task {task_id} vanished during its run"));
                return Ok(());
            };
            let has_child_tasks = store.children(task_id).map_err(|e| e.to_string())?.iter().any(is_task);
            let TaskState { mut state, malformed } = parse_task_state(&node.text);
            if malformed {
                lines.push(malformed_line(task_id));
            }
            let restored: Vec<&str> = LEDGER_KEYS.into_iter().filter(|key| !state.has(key)).collect();
            for key in &restored {
                state.set(key, held.get(key).expect("the held ledger has every key"));
            }
            if !restored.is_empty() {
                lines.push(format!("restored {} on {task_id} from the start of its run", restored.join(", ")));
            }
            let fold = apply_termination(&mut state, has_child_tasks, outcome)?;
            state.set("tokens_in", &(held.counter("tokens_in")? + usage.prompt_tokens).to_string());
            state.set("tokens_out", &(held.counter("tokens_out")? + usage.completion_tokens).to_string());
            write_state(store, task_id, &mut state).map_err(|e| e.to_string())?;
            if let Some(fold) = fold {
                let context = Context::new("summary", "task", fold.value);
                store.add_summary(task_id, task_id, &fold.text, &context).map_err(|e| e.to_string())?;
            }
            state
        };
        for line in lines {
            self.outlet.log(line);
        }
        self.outlet.tree_changed(&self.root);
        let detail = match outcome {
            Outcome::Error { message } => format!(": {message}"),
            _ => String::new(),
        };
        self.outlet.log(format!(
            "{} {task_id}; {} (failures {}, tokens {} in {} out){detail}",
            outcome.name(),
            state.get("status").expect("termination sets status"),
            state.get("failures").expect("the ledger holds failures"),
            state.get("tokens_in").expect("tokens_in was just set"),
            state.get("tokens_out").expect("tokens_out was just set"),
        ));
        Ok(())
    }
}
