//! The node store: one SQLite database, one connection, one table of nodes.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::clock::Clock;
use crate::error::{Result, StoreError};
use crate::node::{
    estimate_tokens, generate_node_id, interpolate, Context, Node, ORDER_STEP, RESERVED_ID,
};
use crate::traverse::{nodes_in, root_of_in, walk_in};

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS nodes (
    id TEXT PRIMARY KEY,
    parent_id TEXT REFERENCES nodes(id),
    text TEXT NOT NULL,
    order_value REAL NOT NULL,
    token_count INTEGER NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    context_type TEXT NOT NULL,
    context_name TEXT NOT NULL,
    context_value TEXT NOT NULL,
    readonly INTEGER NOT NULL CHECK (readonly IN (0, 1)),
    hash TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS nodes_parent_order ON nodes (parent_id, order_value);
";

const COLUMNS: &str = "id, parent_id, text, order_value, token_count, created_at, updated_at, \
                       context_type, context_name, context_value, readonly, hash";

/// Where a created, moved or copied node goes relative to its anchor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    AppendChild,
    Before,
    After,
}

/// A write the store made, reported after it commits.
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::large_enum_variant)]
pub enum Change {
    /// The docmem with this root was written; the node written, or none when the node is
    /// gone or the write touched a whole tree.
    Docmem { root: String, node: Option<Node> },
    /// A docmem was created or deleted.
    Roots,
}

/// Told of every change. It is called while the caller holds the store, so it must only
/// forward (a channel send).
pub type Observer = Box<dyn Fn(Change) + Send>;

pub struct Store {
    conn: Connection,
    clock: Box<dyn Clock>,
    observer: Option<Observer>,
}

/// The parent and order a new node will take; exhausted when the order collides with a bound.
struct Slot {
    parent_id: String,
    order_value: f64,
    exhausted: bool,
}

impl Store {
    pub fn open(path: &Path, clock: Box<dyn Clock>) -> Result<Store> {
        Store::prepare(Connection::open(path)?, clock)
    }

    pub fn open_in_memory(clock: Box<dyn Clock>) -> Result<Store> {
        Store::prepare(Connection::open_in_memory()?, clock)
    }

    fn prepare(conn: Connection, clock: Box<dyn Clock>) -> Result<Store> {
        conn.pragma_update(None, "foreign_keys", "ON")?;
        let _mode: String = conn.query_row("PRAGMA journal_mode = WAL", [], |r| r.get(0))?;
        conn.execute_batch(SCHEMA)?;
        Ok(Store { conn, clock, observer: None })
    }

    /// Sends every later change to the observer, replacing any earlier one.
    pub fn observe(&mut self, observer: Observer) {
        self.observer = Some(observer);
    }

    pub(crate) fn report(&self, change: Change) {
        if let Some(observer) = &self.observer {
            observer(change);
        }
    }

    /// Reports a write to one node of a docmem.
    fn report_node(&self, node: &Node) {
        if self.observer.is_none() {
            return;
        }
        if let Ok(root) = self.root_of(&node.id) {
            self.report(Change::Docmem { root: root.id, node: Some(node.clone()) });
        }
    }

    /// Reports a docmem written as a whole: created, replaced or imported.
    pub(crate) fn report_new_docmem(&self, root_id: &str) {
        self.report(Change::Roots);
        self.report(Change::Docmem { root: root_id.to_string(), node: None });
    }

    pub(crate) fn conn(&self) -> &Connection {
        &self.conn
    }

    pub(crate) fn conn_mut(&mut self) -> &mut Connection {
        &mut self.conn
    }

    pub(crate) fn now(&self) -> String {
        self.clock.now()
    }

    pub fn find(&self, id: &str) -> Result<Option<Node>> {
        find_in(&self.conn, id)
    }

    pub fn require(&self, id: &str) -> Result<Node> {
        require_in(&self.conn, id)
    }

    /// Children of an existing node, ascending by order_value.
    pub fn children(&self, id: &str) -> Result<Vec<Node>> {
        require_in(&self.conn, id)?;
        children_in(&self.conn, id)
    }

    /// Every parentless node, by created_at.
    pub fn roots(&self) -> Result<Vec<Node>> {
        let sql = format!("SELECT {COLUMNS} FROM nodes WHERE parent_id IS NULL ORDER BY created_at, rowid");
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map([], node_from_row)?;
        Ok(rows.collect::<rusqlite::Result<Vec<Node>>>()?)
    }

    /// Creates a docmem: a root with empty text and order 0. Refuses "", "last" and a taken id.
    pub fn create_root(&mut self, id: &str, context: &Context) -> Result<Node> {
        if id.is_empty() {
            return Err(StoreError::EmptyId);
        }
        if id == RESERVED_ID {
            return Err(StoreError::ReservedId);
        }
        let now = self.clock.now();
        let tx = self.conn.transaction()?;
        if find_in(&tx, id)?.is_some() {
            return Err(StoreError::IdTaken { id: id.to_string() });
        }
        let node = new_node(id.to_string(), None, "", 0.0, context, &now);
        insert(&tx, &node)?;
        tx.commit()?;
        self.report(Change::Roots);
        self.report_node(&node);
        Ok(node)
    }

    /// Inserts a writable node with a generated id, placed relative to the anchor.
    pub fn create_node(
        &mut self,
        placement: Placement,
        anchor_id: &str,
        text: &str,
        context: &Context,
    ) -> Result<Node> {
        let now = self.clock.now();
        let tx = self.conn.transaction()?;
        let slot = place(&tx, placement, anchor_id, &now)?;
        let id = fresh_id(&tx)?;
        let node = new_node(id, Some(slot.parent_id), text, slot.order_value, context, &now);
        insert(&tx, &node)?;
        tx.commit()?;
        self.report_node(&node);
        Ok(node)
    }

    /// Replaces the text of the node as it was read; fails if it changed since.
    pub fn update_content(&mut self, read: &Node, text: &str) -> Result<Node> {
        require_writable(&self.conn, read)?;
        let mut node = read.clone();
        node.text = text.to_string();
        node.token_count = estimate_tokens(text);
        let written = write_locked(&self.conn, read, node, &self.clock.now())?;
        self.report_node(&written);
        Ok(written)
    }

    /// Replaces the three context fields of the node as it was read; fails if it changed since.
    pub fn update_context(&mut self, read: &Node, context: &Context) -> Result<Node> {
        require_writable(&self.conn, read)?;
        let mut node = read.clone();
        node.context_type = context.context_type.clone();
        node.context_name = context.context_name.clone();
        node.context_value = context.context_value.clone();
        let written = write_locked(&self.conn, read, node, &self.clock.now())?;
        self.report_node(&written);
        Ok(written)
    }

    /// Deletes the node and every descendant, descendants first.
    pub fn delete_subtree(&mut self, id: &str) -> Result<()> {
        let root = match self.observer {
            Some(_) => self.root_of(id).ok(),
            None => None,
        };
        let tx = self.conn.transaction()?;
        delete_subtree_in(&tx, id)?;
        tx.commit()?;
        let Some(root) = root else {
            return Ok(());
        };
        if root.id == id {
            self.report(Change::Roots);
        }
        self.report(Change::Docmem { root: root.id, node: None });
        Ok(())
    }

    /// Moves a node, with its subtree, relative to a target in the same docmem.
    pub fn move_node(&mut self, placement: Placement, id: &str, target_id: &str) -> Result<Node> {
        let now = self.clock.now();
        let tx = self.conn.transaction()?;
        let node = require_in(&tx, id)?;
        let target = require_in(&tx, target_id)?;
        check_move(&tx, placement, &node, &target)?;
        let slot = place(&tx, placement, target_id, &now)?;
        // Renumbering may have rewritten the node itself, so it is read again.
        let read = require_in(&tx, id)?;
        let mut moved = read.clone();
        moved.parent_id = Some(slot.parent_id);
        moved.order_value = slot.order_value;
        let moved = write_locked(&tx, &read, moved, &now)?;
        tx.commit()?;
        self.report_node(&moved);
        Ok(moved)
    }

    /// Copies a subtree, read whole before anything is written, relative to a target in
    /// any docmem. Returns the copy's top node.
    pub fn copy_node(&mut self, placement: Placement, id: &str, target_id: &str) -> Result<Node> {
        let now = self.clock.now();
        let tx = self.conn.transaction()?;
        let source = walk_in(&tx, id, &|_| true)?;
        let slot = place(&tx, placement, target_id, &now)?;
        let mut places: HashMap<String, (String, f64)> =
            HashMap::from([(id.to_string(), (slot.parent_id, slot.order_value))]);
        let mut copies = Vec::with_capacity(source.len());
        for visit in &source {
            let (parent_id, order_value) = places.remove(&visit.node.id).expect("preorder places a parent first");
            let copy = copy_of(&visit.node, fresh_id(&tx)?, parent_id, order_value, &now);
            insert(&tx, &copy)?;
            for (i, child) in visit.children.iter().enumerate() {
                places.insert(child.id.clone(), (copy.id.clone(), (i + 1) as f64 * ORDER_STEP));
            }
            copies.push(copy);
        }
        tx.commit()?;
        let copy = copies.swap_remove(0);
        self.report_node(&copy);
        Ok(copy)
    }

    /// Puts a new node where the sibling range start..=end was and moves the range under it.
    pub fn add_summary(&mut self, start_id: &str, end_id: &str, text: &str, context: &Context) -> Result<Node> {
        let now = self.clock.now();
        let tx = self.conn.transaction()?;
        let range = sibling_range(&tx, start_id, end_id)?;
        let first = range.first().expect("a range holds its start");
        let last = range.last().expect("a range holds its end");
        let order_value = (first.order_value + last.order_value) / 2.0;
        let parent_id = first.parent_id.clone();
        let summary = new_node(fresh_id(&tx)?, parent_id, text, order_value, context, &now);
        insert(&tx, &summary)?;
        for node in &range {
            let mut moved = node.clone();
            moved.parent_id = Some(summary.id.clone());
            write_locked(&tx, node, moved, &now)?;
        }
        tx.commit()?;
        self.report_node(&summary);
        Ok(summary)
    }
}

/// Deletes the node and every descendant, descendants first, inside the caller's transaction.
pub(crate) fn delete_subtree_in(conn: &Connection, id: &str) -> Result<()> {
    for node in nodes_in(conn, id)?.iter().rev() {
        conn.execute("DELETE FROM nodes WHERE id = ?1", [&node.id])?;
    }
    Ok(())
}

/// Refuses a move across docmems, onto the node itself, beside a root, or to a parent
/// inside the node's own subtree.
fn check_move(conn: &Connection, placement: Placement, node: &Node, target: &Node) -> Result<()> {
    if root_of_in(conn, &node.id)?.id != root_of_in(conn, &target.id)?.id {
        return Err(StoreError::CrossDocmem { id: node.id.clone(), target: target.id.clone() });
    }
    if node.id == target.id {
        return Err(StoreError::MoveOntoSelf { placement });
    }
    let new_parent = match placement {
        Placement::AppendChild => Some(target.id.clone()),
        Placement::Before | Placement::After => target.parent_id.clone(),
    };
    let new_parent = new_parent.ok_or(StoreError::MoveBesideRoot { placement })?;
    let subtree: HashSet<String> = nodes_in(conn, &node.id)?.into_iter().map(|n| n.id).collect();
    if subtree.contains(&new_parent) {
        return Err(StoreError::MoveIntoOwnSubtree { placement, own_child: new_parent == node.id });
    }
    Ok(())
}

/// The siblings from start through end; they must share a parent, not be roots, and be in order.
fn sibling_range(conn: &Connection, start_id: &str, end_id: &str) -> Result<Vec<Node>> {
    let start = require_in(conn, start_id)?;
    let end = require_in(conn, end_id)?;
    if start.parent_id != end.parent_id {
        return Err(StoreError::DifferentParents { start_parent: start.parent_id, end_parent: end.parent_id });
    }
    let parent_id = start.parent_id.clone().ok_or(StoreError::SummaryOfRoot)?;
    let siblings = children_in(conn, &parent_id)?;
    let index = |id: &str| siblings.iter().position(|s| s.id == id).ok_or_else(|| StoreError::NotFound { id: id.to_string() });
    let (first, last) = (index(start_id)?, index(end_id)?);
    if first > last {
        return Err(StoreError::RangeReversed { start_index: first, end_index: last });
    }
    Ok(siblings[first..=last].to_vec())
}

/// A copy of a node with a new id and place: same text, context, token_count and readonly.
fn copy_of(source: &Node, id: String, parent_id: String, order_value: f64, now: &str) -> Node {
    let mut copy = new_node(id, Some(parent_id), &source.text, order_value, &source.context(), now);
    copy.token_count = source.token_count;
    copy.readonly = source.readonly;
    copy
}

/// Refuses a node that is readonly as read or as stored now; a deleted node passes
/// here and fails at the lock.
fn require_writable(conn: &Connection, read: &Node) -> Result<()> {
    let stored_readonly = find_in(conn, &read.id)?.is_some_and(|n| n.readonly);
    if read.readonly || stored_readonly {
        return Err(StoreError::Readonly { id: read.id.clone() });
    }
    Ok(())
}

pub(crate) fn new_node(
    id: String,
    parent_id: Option<String>,
    text: &str,
    order_value: f64,
    context: &Context,
    now: &str,
) -> Node {
    let mut node = Node {
        id,
        parent_id,
        text: text.to_string(),
        order_value,
        token_count: estimate_tokens(text),
        created_at: now.to_string(),
        updated_at: now.to_string(),
        context_type: context.context_type.clone(),
        context_name: context.context_name.clone(),
        context_value: context.context_value.clone(),
        readonly: false,
        hash: String::new(),
    };
    node.hash = node.compute_hash();
    node
}

fn node_from_row(row: &Row) -> rusqlite::Result<Node> {
    Ok(Node {
        id: row.get(0)?,
        parent_id: row.get(1)?,
        text: row.get(2)?,
        order_value: row.get(3)?,
        token_count: row.get(4)?,
        created_at: row.get(5)?,
        updated_at: row.get(6)?,
        context_type: row.get(7)?,
        context_name: row.get(8)?,
        context_value: row.get(9)?,
        readonly: row.get::<_, i64>(10)? == 1,
        hash: row.get(11)?,
    })
}

pub(crate) fn find_in(conn: &Connection, id: &str) -> Result<Option<Node>> {
    let sql = format!("SELECT {COLUMNS} FROM nodes WHERE id = ?1");
    Ok(conn.query_row(&sql, [id], node_from_row).optional()?)
}

pub(crate) fn require_in(conn: &Connection, id: &str) -> Result<Node> {
    find_in(conn, id)?.ok_or_else(|| StoreError::NotFound { id: id.to_string() })
}

pub(crate) fn children_in(conn: &Connection, parent_id: &str) -> Result<Vec<Node>> {
    let sql = format!("SELECT {COLUMNS} FROM nodes WHERE parent_id = ?1 ORDER BY order_value");
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map([parent_id], node_from_row)?;
    Ok(rows.collect::<rusqlite::Result<Vec<Node>>>()?)
}

pub(crate) fn insert(conn: &Connection, node: &Node) -> Result<()> {
    let sql = format!("INSERT INTO nodes ({COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)");
    conn.execute(
        &sql,
        params![
            node.id,
            node.parent_id,
            node.text,
            node.order_value,
            node.token_count,
            node.created_at,
            node.updated_at,
            node.context_type,
            node.context_name,
            node.context_value,
            node.readonly as i64,
            node.hash
        ],
    )?;
    Ok(())
}

/// A generated id that names no node.
fn fresh_id(conn: &Connection) -> Result<String> {
    fresh_id_excluding(conn, &HashSet::new())
}

/// A generated id that names no node and is not among the ids about to be written.
pub(crate) fn fresh_id_excluding(conn: &Connection, pending: &HashSet<String>) -> Result<String> {
    loop {
        let id = generate_node_id();
        if id != RESERVED_ID && !pending.contains(&id) && find_in(conn, &id)?.is_none() {
            return Ok(id);
        }
    }
}

/// The slot for a placement, renumbering the parent's children first when the gap has run out.
fn place(conn: &Connection, placement: Placement, anchor_id: &str, now: &str) -> Result<Slot> {
    let slot = find_slot(conn, placement, anchor_id)?;
    if !slot.exhausted {
        return Ok(slot);
    }
    renumber(conn, &slot.parent_id, now)?;
    find_slot(conn, placement, anchor_id)
}

fn find_slot(conn: &Connection, placement: Placement, anchor_id: &str) -> Result<Slot> {
    let anchor = require_in(conn, anchor_id)?;
    match placement {
        Placement::AppendChild => append_slot(conn, anchor),
        Placement::Before => sibling_slot(conn, anchor, Side::Before),
        Placement::After => sibling_slot(conn, anchor, Side::After),
    }
}

/// Which side of its anchor a sibling is placed on.
#[derive(Clone, Copy, PartialEq)]
enum Side {
    Before,
    After,
}

fn append_slot(conn: &Connection, parent: Node) -> Result<Slot> {
    let last = children_in(conn, &parent.id)?.last().map(|c| c.order_value);
    let order_value = last.map_or(ORDER_STEP, |max| max + ORDER_STEP);
    Ok(Slot { parent_id: parent.id, order_value, exhausted: false })
}

fn sibling_slot(conn: &Connection, anchor: Node, side: Side) -> Result<Slot> {
    let parent_id = anchor
        .parent_id
        .clone()
        .ok_or(StoreError::AnchorIsRoot { placement: if side == Side::Before { Placement::Before } else { Placement::After } })?;
    let siblings = children_in(conn, &parent_id)?;
    let index = siblings
        .iter()
        .position(|s| s.id == anchor.id)
        .ok_or_else(|| StoreError::NotFound { id: anchor.id.clone() })?;
    let (lower, upper, edge) = match side {
        Side::Before => (
            index.checked_sub(1).map(|i| siblings[i].order_value),
            Some(anchor.order_value),
            anchor.order_value - ORDER_STEP,
        ),
        Side::After => (
            Some(anchor.order_value),
            siblings.get(index + 1).map(|s| s.order_value),
            anchor.order_value + ORDER_STEP,
        ),
    };
    let slot = |order_value, exhausted| Slot { parent_id: parent_id.clone(), order_value, exhausted };
    Ok(match (lower, upper) {
        (Some(lo), Some(hi)) => {
            let order_value = interpolate(lo, hi);
            slot(order_value, order_value == lo || order_value == hi)
        }
        _ => slot(edge, false),
    })
}

/// Sets a parent's children to ORDER_STEP, 2 * ORDER_STEP, ... in their current order.
fn renumber(conn: &Connection, parent_id: &str, now: &str) -> Result<()> {
    for (i, child) in children_in(conn, parent_id)?.iter().enumerate() {
        let mut node = child.clone();
        node.order_value = (i + 1) as f64 * ORDER_STEP;
        write_locked(conn, child, node, now)?;
    }
    Ok(())
}

/// Writes a changed node as a compare-and-swap on the hash of the node as read.
fn write_locked(conn: &Connection, read: &Node, mut node: Node, now: &str) -> Result<Node> {
    node.updated_at = now.to_string();
    node.hash = node.compute_hash();
    let written: Option<String> = conn
        .query_row(
            "UPDATE nodes SET parent_id = ?1, text = ?2, order_value = ?3, token_count = ?4, \
             updated_at = ?5, context_type = ?6, context_name = ?7, context_value = ?8, hash = ?9 \
             WHERE id = ?10 AND hash = ?11 RETURNING id",
            params![
                node.parent_id,
                node.text,
                node.order_value,
                node.token_count,
                node.updated_at,
                node.context_type,
                node.context_name,
                node.context_value,
                node.hash,
                read.id,
                read.hash
            ],
            |r| r.get(0),
        )
        .optional()?;
    if written.is_none() {
        let deleted = find_in(conn, &read.id)?.is_none();
        return Err(StoreError::OptimisticLock { id: read.id.clone(), deleted });
    }
    Ok(node)
}
