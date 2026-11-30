//! Shared setup for the R-n tests: a pinned clock and fresh stores.

use std::cell::Cell;
use std::path::PathBuf;

use faihelpers::clock::iso_from_millis;
use faihelpers::{Clock, Context, Node, Placement, Store};
use rusqlite::Connection;

/// 2026-11-30T00:00:00.000Z; each reading of the clock moves it one millisecond on.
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
