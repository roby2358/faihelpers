//! Task state: the {key=value} state block at the start of a task node's text, the
//! outcomes a task run can end with, and the termination table applied to the block.
//! Everything here is pure; the harness does the reading and writing.

use std::sync::LazyLock;

use regex::Regex;

use crate::agent_loop::{Reason, RunError, RunFailure, RunResult};
use crate::model::Blame;

/// Consecutive unproductive runs a task gets when its block has no retry_limit key.
pub const RETRY_LIMIT: u64 = 3;

/// The harness's counters and chat link: restored when a worker has removed them.
pub const LEDGER_KEYS: [&str; 5] = ["attempts", "failures", "chat", "tokens_in", "tokens_out"];

/// The counters set to 0 on a task's first run.
pub const COUNTER_KEYS: [&str; 4] = ["attempts", "failures", "tokens_in", "tokens_out"];

static STATE_BLOCK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*\{([^}]*)\}").expect("valid block pattern"));

/// The pairs of a state block, in their written order.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StateBlock {
    pairs: Vec<(String, String)>,
}

impl StateBlock {
    pub fn new() -> StateBlock {
        StateBlock { pairs: Vec::new() }
    }

    pub fn from_pairs(pairs: &[(&str, &str)]) -> StateBlock {
        let mut state = StateBlock::new();
        for (key, value) in pairs {
            state.set(key, value);
        }
        state
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    pub fn has(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    /// Replaces the value in place, or appends the pair when the key is new.
    pub fn set(&mut self, key: &str, value: &str) {
        match self.pairs.iter_mut().find(|(k, _)| k == key) {
            Some(pair) => pair.1 = value.to_string(),
            None => self.pairs.push((key.to_string(), value.to_string())),
        }
    }

    pub fn pairs(&self) -> &[(String, String)] {
        &self.pairs
    }

    /// The space-separated ids of the read key; none when absent.
    pub fn read_list(&self) -> Vec<String> {
        self.get("read").unwrap_or("").split_whitespace().map(str::to_string).collect()
    }

    /// The task's own retry_limit, or RETRY_LIMIT when the key is absent.
    pub fn retry_limit(&self) -> Result<u64, String> {
        match self.get("retry_limit") {
            Some(_) => self.counter("retry_limit"),
            None => Ok(RETRY_LIMIT),
        }
    }

    /// A whole-number key the harness relies on.
    pub fn counter(&self, key: &str) -> Result<u64, String> {
        let value = self.get(key).ok_or_else(|| format!("state block missing {key}"))?;
        value.parse().map_err(|_| format!("state block key {key} is not a whole number: {value}"))
    }

    /// {key=value, key=value}
    pub fn format(&self) -> String {
        let pairs: Vec<String> = self.pairs.iter().map(|(k, v)| format!("{k}={v}")).collect();
        format!("{{{}}}", pairs.join(", "))
    }
}

/// What the start of a text holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockParse {
    /// No {...} at the start.
    Missing,
    /// A pair without "=".
    Malformed,
    Pairs(StateBlock),
}

/// The first {...} after optional whitespace, split on commas, each pair on its first "=",
/// keys and values trimmed, empty pairs skipped.
pub fn parse_block(text: &str) -> BlockParse {
    let Some(captures) = STATE_BLOCK.captures(text) else {
        return BlockParse::Missing;
    };
    let mut state = StateBlock::new();
    for pair in captures[1].split(',').filter(|p| !p.trim().is_empty()) {
        let Some((key, value)) = pair.split_once('=') else {
            return BlockParse::Malformed;
        };
        state.set(key.trim(), value.trim());
    }
    BlockParse::Pairs(state)
}

/// A task's state and whether its block was malformed: no block reads as {status=queued},
/// a malformed one as empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskState {
    pub state: StateBlock,
    pub malformed: bool,
}

pub fn parse_task_state(text: &str) -> TaskState {
    match parse_block(text) {
        BlockParse::Missing => TaskState { state: StateBlock::from_pairs(&[("status", "queued")]), malformed: false },
        BlockParse::Malformed => TaskState { state: StateBlock::new(), malformed: true },
        BlockParse::Pairs(state) => TaskState { state, malformed: false },
    }
}

/// The text with its block replaced in place, or a block put on a new first line; the
/// instruction is never touched.
pub fn write_state_block(text: &str, state: &StateBlock) -> String {
    match STATE_BLOCK.find(text) {
        Some(found) => format!("{}{}", state.format(), &text[found.end()..]),
        None => format!("{}\n{text}", state.format()),
    }
}

/// The text after the block and one newline; the whole text when there is no block.
pub fn instruction_text(text: &str) -> &str {
    match STATE_BLOCK.find(text) {
        Some(found) => {
            let rest = &text[found.end()..];
            rest.strip_prefix('\n').unwrap_or(rest)
        }
        None => text,
    }
}

// ─── Outcomes ───────────────────────────────────────────────────────────────

/// How one task run ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Finish { summary: String },
    Suspend { work_done: bool },
    NoCommands,
    DepthLimit,
    /// A model failure blamed on the request, or any other failure of the run.
    Error { message: String },
    /// The user stopped the harness.
    Aborted,
    /// A model failure blamed on the service that survived its retries.
    ServiceError { message: String },
    Budget,
}

impl Outcome {
    pub fn name(&self) -> &'static str {
        match self {
            Outcome::Finish { .. } => "finish",
            Outcome::Suspend { .. } => "suspend",
            Outcome::NoCommands => "no_commands",
            Outcome::DepthLimit => "depth_limit",
            Outcome::Error { .. } => "error",
            Outcome::Aborted => "aborted",
            Outcome::ServiceError { .. } => "service_error",
            Outcome::Budget => "budget",
        }
    }

    /// How an agent run came out.
    pub fn of_run(run: &Result<RunResult, RunFailure>) -> Outcome {
        match run {
            Ok(result) => Outcome::of_result(result),
            Err(failure) => Outcome::of_error(&failure.error),
        }
    }

    fn of_result(result: &RunResult) -> Outcome {
        match result.reason {
            Reason::Finish => Outcome::Finish { summary: result.summary.clone().unwrap_or_default() },
            Reason::Suspend => Outcome::Suspend { work_done: result.work_done },
            Reason::NoCommands => Outcome::NoCommands,
            Reason::DepthLimit => Outcome::DepthLimit,
            Reason::Budget => Outcome::Budget,
        }
    }

    pub fn of_error(error: &RunError) -> Outcome {
        match error {
            RunError::Cancelled => Outcome::Aborted,
            RunError::Model(model) if model.blame() == Some(Blame::Service) => {
                Outcome::ServiceError { message: model.to_string() }
            }
            RunError::Model(model) => Outcome::Error { message: model.to_string() },
            RunError::Store(store) => Outcome::Error { message: store.to_string() },
        }
    }

    /// The line the harness logs when this outcome stops it; none when it continues or
    /// when the user stopped it.
    pub fn halt_line(&self) -> Option<String> {
        match self {
            Outcome::ServiceError { message } => Some(format!("API unavailable ({message}); stopped, tasks left queued")),
            Outcome::Budget => Some(BUDGET_LINE.to_string()),
            _ => None,
        }
    }

    /// Whether the harness selects again after this outcome.
    pub fn continues(&self) -> bool {
        !matches!(self, Outcome::Aborted | Outcome::ServiceError { .. } | Outcome::Budget)
    }
}

/// Logged when the session budget stops the harness.
pub const BUDGET_LINE: &str = "token budget reached; stopped";

// ─── Termination table ──────────────────────────────────────────────────────

/// The summary a task is folded under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fold {
    /// done or failed: the summary's context value.
    pub value: &'static str,
    pub text: String,
}

/// Where a task that is not finished rests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rest {
    /// waiting when it has child tasks, else queued.
    ByChildren,
    Queued,
}

/// One charged row of the termination table.
struct Charge {
    adds_failure: bool,
    rest: Rest,
    /// The fold text when failures reach the retry limit.
    reason: String,
}

/// The charged rows; finish and the uncharged outcomes have none.
fn charge(outcome: &Outcome) -> Option<Charge> {
    let no_progress = || "no progress".to_string();
    match outcome {
        Outcome::Suspend { work_done } => Some(Charge { adds_failure: !work_done, rest: Rest::ByChildren, reason: no_progress() }),
        Outcome::NoCommands => Some(Charge { adds_failure: true, rest: Rest::ByChildren, reason: no_progress() }),
        Outcome::Error { message } => Some(Charge { adds_failure: true, rest: Rest::Queued, reason: message.clone() }),
        Outcome::DepthLimit => Some(Charge { adds_failure: true, rest: Rest::Queued, reason: "depth limit reached".to_string() }),
        Outcome::Finish { .. } | Outcome::Aborted | Outcome::ServiceError { .. } | Outcome::Budget => None,
    }
}

/// Applies the termination table to the block as re-read after the run. Returns the fold,
/// if the task is to be folded. A charged outcome needs a whole-number failures key.
pub fn apply_termination(state: &mut StateBlock, has_child_tasks: bool, outcome: &Outcome) -> Result<Option<Fold>, String> {
    if let Outcome::Finish { summary } = outcome {
        state.set("failures", "0");
        state.set("status", "done");
        return Ok(Some(Fold { value: "done", text: summary.clone() }));
    }
    let Some(row) = charge(outcome) else {
        state.set("status", "queued");
        return Ok(None);
    };
    let failures = if row.adds_failure { state.counter("failures")? + 1 } else { 0 };
    state.set("failures", &failures.to_string());
    if failures >= state.retry_limit()? {
        state.set("status", "failed");
        return Ok(Some(Fold { value: "failed", text: row.reason }));
    }
    let status = match (row.rest, has_child_tasks) {
        (Rest::ByChildren, true) => "waiting",
        _ => "queued",
    };
    state.set("status", status);
    Ok(None)
}
