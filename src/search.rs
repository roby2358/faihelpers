//! Search: literal, wildcard and regex, all through one regular-expression engine for
//! both the node filter and the snippet.

use std::collections::HashMap;

use regex::{Regex, RegexBuilder};

use crate::error::{Result, StoreError};
use crate::node::Node;
use crate::store::Store;
use crate::traverse::{ancestry_in, walk_in};

pub const SEARCH_LIMIT: usize = 50;
pub const SNIPPET_RADIUS: usize = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchMode {
    Literal,
    Wildcard,
    Regex,
}

/// A matching node, the id path from its root down to it, and the text around the first
/// match; no snippet when only a context field matched.
#[derive(Debug, Clone, PartialEq)]
pub struct SearchHit {
    pub node: Node,
    pub path: Vec<String>,
    pub snippet: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SearchResult {
    pub hits: Vec<SearchHit>,
    pub truncated: bool,
}

impl Store {
    /// Nodes under start whose text or a context field matches, by depth then order,
    /// at most SEARCH_LIMIT of them.
    pub fn search(&self, start_id: &str, mode: SearchMode, pattern: &str) -> Result<SearchResult> {
        let matcher = build_matcher(mode, pattern)?;
        let conn = self.conn();
        let ancestors: Vec<String> = ancestry_in(conn, start_id)?.into_iter().map(|n| n.id).collect();
        // Paths are seeded with the start's parent, so every visited node finds its parent's path.
        let mut paths: HashMap<String, Vec<String>> = HashMap::new();
        if let [above @ .., parent_id, _] = ancestors.as_slice() {
            paths.insert(parent_id.clone(), [above, std::slice::from_ref(parent_id)].concat());
        }
        let mut matches = Vec::new();
        for visit in walk_in(conn, start_id, &|_| true)? {
            let parent_path = match &visit.node.parent_id {
                Some(parent_id) => paths.get(parent_id).expect("preorder visits a parent first").clone(),
                None => Vec::new(),
            };
            let path = [parent_path, vec![visit.node.id.clone()]].concat();
            if node_matches(&matcher, &visit.node) {
                matches.push((visit.depth, path.clone(), visit.node.clone()));
            }
            paths.insert(visit.node.id, path);
        }
        matches.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.order_value.total_cmp(&b.2.order_value)));
        let truncated = matches.len() > SEARCH_LIMIT;
        let hits = matches
            .into_iter()
            .take(SEARCH_LIMIT)
            .map(|(_, path, node)| SearchHit { snippet: snippet(&node.text, &matcher), path, node })
            .collect();
        Ok(SearchResult { hits, truncated })
    }
}

/// The case-insensitive, unanchored expression a mode makes of its pattern.
pub fn build_matcher(mode: SearchMode, pattern: &str) -> Result<Regex> {
    if pattern.is_empty() {
        return Err(StoreError::EmptyPattern);
    }
    let source = match mode {
        SearchMode::Literal => regex::escape(pattern),
        SearchMode::Wildcard => wildcard_source(pattern),
        SearchMode::Regex => pattern.to_string(),
    };
    RegexBuilder::new(&source)
        .case_insensitive(true)
        .build()
        .map_err(|e| StoreError::InvalidPattern { message: e.to_string() })
}

/// * is the shortest run of any characters, ? any one character, newlines included.
fn wildcard_source(pattern: &str) -> String {
    pattern
        .chars()
        .map(|c| match c {
            '*' => "(?s:.*?)".to_string(),
            '?' => "(?s:.)".to_string(),
            other => regex::escape(&other.to_string()),
        })
        .collect()
}

fn node_matches(matcher: &Regex, node: &Node) -> bool {
    [&node.text, &node.context_type, &node.context_name, &node.context_value]
        .iter()
        .any(|field| matcher.is_match(field))
}

/// The first match with SNIPPET_RADIUS characters each side, whitespace collapsed, long
/// bodies elided in the middle, and an ellipsis on each side the window cut.
pub fn snippet(text: &str, matcher: &Regex) -> Option<String> {
    let found = matcher.find(text)?;
    let chars: Vec<char> = text.chars().collect();
    let match_start = text[..found.start()].chars().count();
    let match_end = match_start + found.as_str().chars().count();
    let start = match_start.saturating_sub(SNIPPET_RADIUS);
    let end = (match_end + SNIPPET_RADIUS).min(chars.len());
    let window: String = chars[start..end].iter().collect();
    let body: Vec<char> = window.split_whitespace().collect::<Vec<_>>().join(" ").chars().collect();
    let half = 2 * SNIPPET_RADIUS;
    let body: String = if body.len() > 2 * half {
        let head: String = body[..half].iter().collect();
        let tail: String = body[body.len() - half..].iter().collect();
        format!("{head} […] {tail}")
    } else {
        body.into_iter().collect()
    };
    let prefix = if start > 0 { "…" } else { "" };
    let suffix = if end < chars.len() { "…" } else { "" };
    Some(format!("{prefix}{body}{suffix}"))
}
