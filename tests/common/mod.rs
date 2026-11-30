//! Shared setup for the R-n tests: a pinned clock, fresh stores, trees built from a
//! description, and whole-table snapshots.

use std::cell::Cell;
use std::collections::HashMap;
use std::path::PathBuf;

use faihelpers::clock::iso_from_millis;
use faihelpers::{
    execute_response, Call, Clock, CommandResult, Context, Execution, FocusRegistry, Node, Placement, Router, Store,
    Workspace,
};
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
