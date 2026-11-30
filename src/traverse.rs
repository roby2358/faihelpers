//! Read-only tree rules: preorder walk, subtree nodes, serialize, structure, expand to
//! length, and root of node.

use std::collections::HashSet;

use rusqlite::Connection;

use crate::error::{Result, StoreError};
use crate::node::{metadata_line, Node};
use crate::store::{children_in, require_in, Store};

/// One node of a preorder walk, with its children in order and its depth below the start.
#[derive(Debug, Clone, PartialEq)]
pub struct Visit {
    pub node: Node,
    pub children: Vec<Node>,
    pub depth: usize,
}

/// The nodes of a subtree that fit a token budget, and the length of the full priority list.
#[derive(Debug, Clone, PartialEq)]
pub struct Expansion {
    pub nodes: Vec<Node>,
    pub total: usize,
}

impl Store {
    /// Preorder from start; a node's children are visited only when descend(node) is true.
    pub fn walk(&self, start_id: &str, descend: &dyn Fn(&Node) -> bool) -> Result<Vec<Visit>> {
        walk_in(self.conn(), start_id, descend)
    }

    /// The start node and every descendant, in preorder.
    pub fn nodes(&self, start_id: &str) -> Result<Vec<Node>> {
        nodes_in(self.conn(), start_id)
    }

    /// The texts of the subtree in preorder, without any root or blank text, joined by a blank line.
    pub fn serialize(&self, start_id: &str) -> Result<String> {
        let texts: Vec<String> = self
            .nodes(start_id)?
            .into_iter()
            .filter(|n| n.parent_id.is_some() && !n.text.trim().is_empty())
            .map(|n| n.text)
            .collect();
        Ok(texts.join("\n\n"))
    }

    /// One line per node: two spaces per depth, a dash, the metadata line.
    pub fn structure(&self, start_id: &str) -> Result<String> {
        let lines: Vec<String> = self
            .walk(start_id, &|_| true)?
            .iter()
            .map(|v| format!("{}- {}", "  ".repeat(v.depth), metadata_line(&v.node)))
            .collect();
        Ok(lines.join("\n"))
    }

    /// Reverse breadth-first priority cut at the first node that overflows the budget,
    /// returned in preorder; a summary other than the start is never descended into.
    pub fn expand_to_length(&self, start_id: &str, max_tokens: i64) -> Result<Expansion> {
        let conn = self.conn();
        let start = require_in(conn, start_id)?;
        let stands_in = |n: &Node| n.is_summary() && n.id != start.id;
        let priority = reverse_levels(conn, &start, &stands_in)?;
        let mut spent = 0;
        let taken: HashSet<String> = priority
            .iter()
            .take_while(|n| {
                spent += n.token_count;
                spent <= max_tokens
            })
            .map(|n| n.id.clone())
            .collect();
        let nodes = walk_in(conn, start_id, &|n| taken.contains(&n.id) && !stands_in(n))?
            .into_iter()
            .filter(|v| taken.contains(&v.node.id))
            .map(|v| v.node)
            .collect();
        Ok(Expansion { nodes, total: priority.len() })
    }

    /// The root reached by following parent links from the node.
    pub fn root_of(&self, id: &str) -> Result<Node> {
        root_of_in(self.conn(), id)
    }
}

pub(crate) fn walk_in(conn: &Connection, start_id: &str, descend: &dyn Fn(&Node) -> bool) -> Result<Vec<Visit>> {
    let mut stack = vec![(require_in(conn, start_id)?, 0)];
    let mut visits = Vec::new();
    while let Some((node, depth)) = stack.pop() {
        let children = children_in(conn, &node.id)?;
        if descend(&node) {
            stack.extend(children.iter().rev().map(|c| (c.clone(), depth + 1)));
        }
        visits.push(Visit { node, children, depth });
    }
    Ok(visits)
}

pub(crate) fn nodes_in(conn: &Connection, start_id: &str) -> Result<Vec<Node>> {
    Ok(walk_in(conn, start_id, &|_| true)?.into_iter().map(|v| v.node).collect())
}

/// The chain of nodes from the root down to the node; error on a missing parent or a repeat.
pub(crate) fn ancestry_in(conn: &Connection, id: &str) -> Result<Vec<Node>> {
    let mut chain = vec![require_in(conn, id)?];
    let mut seen = HashSet::from([id.to_string()]);
    while let Some(parent_id) = chain.last().and_then(|n| n.parent_id.clone()) {
        if !seen.insert(parent_id.clone()) {
            return Err(StoreError::Cycle { id: parent_id });
        }
        chain.push(require_in(conn, &parent_id)?);
    }
    chain.reverse();
    Ok(chain)
}

pub(crate) fn root_of_in(conn: &Connection, id: &str) -> Result<Node> {
    Ok(ancestry_in(conn, id)?.swap_remove(0))
}

/// Levels from the start, each listed right to left, not below a node that stands in.
fn reverse_levels(conn: &Connection, start: &Node, stands_in: &dyn Fn(&Node) -> bool) -> Result<Vec<Node>> {
    let mut priority = Vec::new();
    let mut level = vec![start.clone()];
    while !level.is_empty() {
        let mut next = Vec::new();
        for node in level.iter().filter(|n| !stands_in(n)) {
            next.extend(children_in(conn, &node.id)?);
        }
        priority.extend(level.into_iter().rev());
        level = next;
    }
    Ok(priority)
}
