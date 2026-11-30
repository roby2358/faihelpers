//! The supervisor: the owner that outlives a single harness session. It holds at most one
//! started harness in the process, refuses a second start, keeps the last LOG_RING log
//! lines, and makes the hand edits to tasks, refusing them while their docmem's harness
//! is started.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use crate::clock::Clock;
use crate::commands::Memory;
use crate::harness::{is_task, is_task_docmem, write_state, Harness, TASK_CONTEXT_TYPE, TASK_LIST_CONTEXT_TYPE};
use crate::model::ModelSource;
use crate::node::{Context, Node};
use crate::store::{Placement, Store};
use crate::task_state::parse_task_state;

/// Harness log lines kept in memory.
pub const LOG_RING: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HarnessState {
    Started,
    Stopped,
}

/// What the harness exposes: its state, the docmem it was last started on, the task being
/// run, and the session's model, budget and tokens spent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HarnessStatus {
    pub state: HarnessState,
    pub root: Option<String>,
    pub current: Option<String>,
    pub model: Option<String>,
    pub budget: Option<u64>,
    pub spent: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogLine {
    pub at: String,
    pub line: String,
}

/// What the harness reports, for the server to forward as events.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HarnessEvent {
    /// The harness started, stopped, moved to another task, or added a run's tokens.
    Status(HarnessStatus),
    Log(LogLine),
    /// The harness wrote to this docmem.
    TreeChanged { root: String },
    /// A model call is about to wait before retrying; the notice is also logged.
    RetryWait { message: String, delay: Duration },
}

/// Receives every event. It is called from inside the session, sometimes while the memory
/// lock is held, so it must only forward (a channel send) and never lock the memory or call
/// the supervisor.
pub type Reporter = Arc<dyn Fn(HarnessEvent) + Send + Sync>;

struct Board {
    status: HarnessStatus,
    log: VecDeque<LogLine>,
    cancel: Option<CancellationToken>,
}

/// The board, the log clock and the reporter, shared by the supervisor and its session.
#[derive(Clone)]
pub struct Outlet {
    board: Arc<Mutex<Board>>,
    clock: Arc<Mutex<Box<dyn Clock>>>,
    reporter: Reporter,
}

impl Outlet {
    fn board(&self) -> MutexGuard<'_, Board> {
        self.board.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn status(&self) -> HarnessStatus {
        self.board().status.clone()
    }

    pub fn log(&self, line: String) {
        let at = self.clock.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).now();
        let entry = LogLine { at, line };
        {
            let mut board = self.board();
            if board.log.len() == LOG_RING {
                board.log.pop_front();
            }
            board.log.push_back(entry.clone());
        }
        (self.reporter)(HarnessEvent::Log(entry));
    }

    pub fn update(&self, change: impl FnOnce(&mut HarnessStatus)) {
        let status = {
            let mut board = self.board();
            change(&mut board.status);
            board.status.clone()
        };
        (self.reporter)(HarnessEvent::Status(status));
    }

    pub fn tree_changed(&self, root: &str) {
        (self.reporter)(HarnessEvent::TreeChanged { root: root.to_string() });
    }

    pub fn retry_wait(&self, message: String, delay: Duration) {
        self.log(message.clone());
        (self.reporter)(HarnessEvent::RetryWait { message, delay });
    }

    /// The session has ended.
    pub fn stopped(&self) {
        self.board().cancel = None;
        self.update(|status| {
            status.state = HarnessState::Stopped;
            status.current = None;
        });
    }
}

/// A sibling direction for moving a task by hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
}

/// Holds at most one started harness in the process.
pub struct Supervisor<S: ModelSource> {
    memory: Arc<Mutex<Memory>>,
    source: Arc<S>,
    outlet: Outlet,
}

impl<S: ModelSource> Supervisor<S> {
    /// clock stamps the log lines.
    pub fn new(memory: Arc<Mutex<Memory>>, source: S, clock: Box<dyn Clock>, reporter: Reporter) -> Supervisor<S> {
        let status = HarnessStatus { state: HarnessState::Stopped, root: None, current: None, model: None, budget: None, spent: 0 };
        let board = Board { status, log: VecDeque::new(), cancel: None };
        let outlet = Outlet { board: Arc::new(Mutex::new(board)), clock: Arc::new(Mutex::new(clock)), reporter };
        Supervisor { memory, source: Arc::new(source), outlet }
    }

    pub fn status(&self) -> HarnessStatus {
        self.outlet.status()
    }

    /// The recent log lines, oldest first.
    pub fn log_lines(&self) -> Vec<LogLine> {
        self.outlet.board().log.iter().cloned().collect()
    }

    fn lock(&self) -> MutexGuard<'_, Memory> {
        self.memory.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Starts a session on the task docmem, spawned as one async task on the current tokio
    /// runtime. Refused while a harness is started, without a key, with an empty model, a
    /// budget that is not a positive whole number, or a root that is not a task docmem.
    pub fn start(&self, root: &str, model: &str, budget: Option<u64>) -> Result<JoinHandle<()>, String> {
        if self.status().state == HarnessState::Started {
            return Err("a harness is already running".to_string());
        }
        self.source.check()?;
        let model = model.trim();
        if model.is_empty() {
            return Err("a model is required".to_string());
        }
        if budget == Some(0) {
            return Err("token budget must be a positive whole number".to_string());
        }
        let is_task_root = self.lock().store.find(root).map_err(|e| e.to_string())?.is_some_and(|n| is_task_docmem(&n));
        if !is_task_root {
            return Err(format!("{root} is not a task docmem"));
        }
        let cancel = CancellationToken::new();
        let status = {
            let mut board = self.outlet.board();
            if board.status.state == HarnessState::Started {
                return Err("a harness is already running".to_string());
            }
            board.cancel = Some(cancel.clone());
            board.status = HarnessStatus {
                state: HarnessState::Started,
                root: Some(root.to_string()),
                current: None,
                model: Some(model.to_string()),
                budget,
                spent: 0,
            };
            board.status.clone()
        };
        (self.outlet.reporter)(HarnessEvent::Status(status));
        let harness = Harness {
            root: root.to_string(),
            model: model.to_string(),
            budget,
            memory: self.memory.clone(),
            source: self.source.clone(),
            cancel,
            outlet: self.outlet.clone(),
        };
        Ok(tokio::spawn(harness.run()))
    }

    /// Cancels the session: the model call in flight is abandoned and its task ends as
    /// aborted; the state turns stopped when the session has ended. Nothing to stop: no-op.
    pub fn stop(&self) {
        let Some(cancel) = self.outlet.board().cancel.clone() else {
            return;
        };
        self.outlet.log("stop requested".to_string());
        cancel.cancel();
    }

    // ─── Hand edits ─────────────────────────────────────────────────────────

    /// Refuses an edit to a node of the task docmem whose harness is started.
    pub fn check_hand_edit(&self, store: &Store, id: &str) -> Result<(), String> {
        let status = self.status();
        if status.state != HarnessState::Started {
            return Ok(());
        }
        let root = store.root_of(id).map_err(|e| e.to_string())?;
        if status.root.as_deref() == Some(root.id.as_str()) {
            return Err("stop the harness before editing tasks by hand".to_string());
        }
        Ok(())
    }

    /// The task node, after the started-harness check.
    fn editable_task(&self, store: &Store, id: &str) -> Result<Node, String> {
        self.check_hand_edit(store, id)?;
        let node = store.require(id).map_err(|e| e.to_string())?;
        if !is_task(&node) {
            return Err(format!("{id} is not a task"));
        }
        Ok(node)
    }

    /// Appends "{status=queued}\n<text>" as the last child of the task root; allowed in every state.
    pub fn add_task(&self, root: &str, text: &str, lens: &str) -> Result<Node, String> {
        let text = text.trim();
        if text.is_empty() {
            return Err("task text is empty".to_string());
        }
        let mut memory = self.lock();
        let is_task_root = memory.store.find(root).map_err(|e| e.to_string())?.is_some_and(|n| is_task_docmem(&n));
        if !is_task_root {
            return Err(format!("{root} is not a task docmem"));
        }
        let context = Context::new(TASK_CONTEXT_TYPE, lens.trim(), "");
        let task_text = format!("{{status=queued}}\n{text}");
        memory.store.create_node(Placement::AppendChild, root, &task_text, &context).map_err(|e| e.to_string())
    }

    /// Replaces the whole text of a task, state block included.
    pub fn edit_task(&self, id: &str, text: &str) -> Result<Node, String> {
        let mut memory = self.lock();
        let node = self.editable_task(&memory.store, id)?;
        memory.store.update_content(&node, text).map_err(|e| e.to_string())
    }

    /// status = queued.
    pub fn requeue_task(&self, id: &str) -> Result<Node, String> {
        let mut memory = self.lock();
        let node = self.editable_task(&memory.store, id)?;
        let mut state = parse_task_state(&node.text).state;
        state.set("status", "queued");
        write_state(&mut memory.store, id, &mut state).map_err(|e| e.to_string())
    }

    /// Moves the task before its previous sibling or after its next; at the end it stays put.
    pub fn move_task(&self, id: &str, direction: Direction) -> Result<Node, String> {
        let mut memory = self.lock();
        let node = self.editable_task(&memory.store, id)?;
        let parent = node.parent_id.clone().ok_or_else(|| format!("{id} is not a task"))?;
        let siblings = memory.store.children(&parent).map_err(|e| e.to_string())?;
        let index = siblings.iter().position(|s| s.id == node.id).expect("a node is among its parent's children");
        let (target, placement) = match direction {
            Direction::Up => (index.checked_sub(1).map(|i| &siblings[i]), Placement::Before),
            Direction::Down => (siblings.get(index + 1), Placement::After),
        };
        let Some(target) = target else {
            return Ok(node);
        };
        memory.store.move_node(placement, id, &target.id).map_err(|e| e.to_string())
    }

    /// Deletes the task and its subtree.
    pub fn delete_task(&self, id: &str) -> Result<(), String> {
        let mut memory = self.lock();
        self.editable_task(&memory.store, id)?;
        memory.store.delete_subtree(id).map_err(|e| e.to_string())
    }

    /// A root with context task_list:<id>:<now>; allowed in every state.
    pub fn create_task_docmem(&self, id: &str) -> Result<Node, String> {
        let mut memory = self.lock();
        let now = memory.store.now();
        memory.store.create_root(id, &Context::new(TASK_LIST_CONTEXT_TYPE, id, &now)).map_err(|e| e.to_string())
    }
}
