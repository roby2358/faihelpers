//! Chat docmems: the one chat test, session creation, recording messages, and the message
//! list a model is sent on each call.

use std::collections::HashMap;

use serde_json::{json, Value};

use crate::error::Result;
use crate::focus::FocusRegistry;
use crate::node::{metadata_line, Context, Node};
use crate::prompts::tool_prompts;
use crate::seed::ROOT_PROMPT_ID;
use crate::store::{Placement, Store};
use crate::traverse::Expansion;

/// The context type of a chat docmem's root.
pub const CHAT_SESSION_CONTEXT_TYPE: &str = "chat_session";
const MESSAGE_CONTEXT_TYPE: &str = "message";
const ROLE_CONTEXT_NAME: &str = "role";

/// Estimated tokens per docmem context message.
pub const EXPAND_MAX_TOKENS: i64 = 20000;

/// The one test of whether a docmem is a chat: its root's context type.
pub fn is_chat(root: &Node) -> bool {
    root.parent_id.is_none() && root.context_type == CHAT_SESSION_CONTEXT_TYPE
}

/// Creates the root of a chat docmem, context chat_session:date:<now>.
pub fn create_chat_session(store: &mut Store, chat_id: &str) -> Result<Node> {
    let now = store.now();
    store.create_root(chat_id, &Context::new(CHAT_SESSION_CONTEXT_TYPE, "date", &now))
}

/// The role of a message the loop records.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    User,
    Assistant,
}

impl Role {
    pub fn name(self) -> &'static str {
        match self {
            Role::User => "user",
            Role::Assistant => "assistant",
        }
    }
}

/// Appends a message node as the last child of the chat root.
pub fn append_message(store: &mut Store, chat_id: &str, role: Role, text: &str) -> Result<Node> {
    let context = Context::new(MESSAGE_CONTEXT_TYPE, ROLE_CONTEXT_NAME, role.name());
    store.create_node(Placement::AppendChild, chat_id, text, &context)
}

/// What one agent sees: its chat, its read-set (none: every non-chat docmem) and its lens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatView {
    pub chat_id: String,
    pub read_set: Option<Vec<String>>,
    pub lens: Option<String>,
}

fn system(content: String) -> Value {
    json!({ "role": "system", "content": content })
}

fn cached_system(content: String) -> Value {
    json!({ "role": "system", "content": content, "cache_control": { "type": "ephemeral" } })
}

/// The message list, most stable first: root prompt, lens, tool prompts, roster, docmem
/// context messages least recently updated first, then the chat's children.
pub fn message_list(store: &Store, focus: &mut FocusRegistry, view: &ChatView) -> Result<Vec<Value>> {
    let mut messages = Vec::new();
    messages.extend(serialized_docmem(store, ROOT_PROMPT_ID)?.map(cached_system));
    if let Some(lens) = &view.lens {
        messages.extend(serialized_docmem(store, lens)?.map(cached_system));
    }
    messages.push(cached_system(tool_prompts()));
    let roots = store.roots()?;
    messages.push(roster(&roots));
    let mut entries = match &view.read_set {
        Some(ids) => read_set_entries(store, ids)?,
        None => docmem_entries(store, focus, &roots)?,
    };
    entries.sort_by(|a, b| {
        code_unit_order(&a.last_updated, &b.last_updated).then_with(|| code_unit_order(&a.id, &b.id))
    });
    messages.extend(entries.into_iter().map(|e| system(e.text)));
    for child in store.children(&view.chat_id)? {
        messages.extend(chat_messages(&child));
    }
    Ok(messages)
}

/// The serialized docmem, or nothing when it is missing or serializes to nothing.
fn serialized_docmem(store: &Store, root_id: &str) -> Result<Option<String>> {
    if store.find(root_id)?.is_none() {
        return Ok(None);
    }
    Ok(Some(store.serialize(root_id)?).filter(|s| !s.is_empty()))
}

/// Order by UTF-16 code unit, as the specification sorts text.
fn code_unit_order(a: &str, b: &str) -> std::cmp::Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

fn roster(roots: &[Node]) -> Value {
    let mut ids: Vec<&str> = roots.iter().filter(|r| !is_chat(r)).map(|r| r.id.as_str()).collect();
    ids.sort_by(|a, b| code_unit_order(a, b));
    system(format!("$ System.docmem_roots()\n\n{}", ids.join("\n")))
}

/// One docmem context message and its sort key.
struct Entry {
    text: String,
    last_updated: String,
    id: String,
}

impl Entry {
    fn of(id: &str, focus_node: Option<&str>, expansion: &Expansion) -> Option<Entry> {
        let last_updated = expansion.nodes.iter().map(|n| n.updated_at.as_str()).max()?.to_string();
        Some(Entry { text: context_message(id, focus_node, expansion), last_updated, id: id.to_string() })
    }
}

/// Every docmem that is neither a chat nor the root prompt, from its focus node when set.
fn docmem_entries(store: &Store, focus: &mut FocusRegistry, roots: &[Node]) -> Result<Vec<Entry>> {
    let mut entries = Vec::new();
    for root in roots.iter().filter(|r| !is_chat(r) && r.id != ROOT_PROMPT_ID) {
        let start = focus.resolve(store, &root.id)?;
        let focus_node = Some(start.as_str()).filter(|s| *s != root.id);
        let expansion = store.expand_to_length(&start, EXPAND_MAX_TOKENS)?;
        entries.extend(Entry::of(&root.id, focus_node, &expansion));
    }
    Ok(entries)
}

/// One message per read-set id that names a node, expanded from that node, focus ignored.
fn read_set_entries(store: &Store, ids: &[String]) -> Result<Vec<Entry>> {
    let mut entries = Vec::new();
    for id in ids {
        if store.find(id)?.is_none() {
            continue;
        }
        let expansion = store.expand_to_length(id, EXPAND_MAX_TOKENS)?;
        entries.extend(Entry::of(id, None, &expansion));
    }
    Ok(entries)
}

/// A docmem as a model sees it: the focus and partial markers, then one block per node,
/// its metadata line indented two spaces per depth below the start, then its text.
pub fn context_message(docmem_id: &str, focus_node: Option<&str>, expansion: &Expansion) -> String {
    let start = focus_node.unwrap_or(docmem_id);
    let mut markers = Vec::new();
    if let Some(node) = focus_node {
        markers.push(format!(
            "[focus: showing only the subtree of {node} within docmem {docmem_id}; \
             call docmem_focus(\"{docmem_id}\", \"{docmem_id}\") to restore the full tree]"
        ));
    }
    if expansion.nodes.len() < expansion.total {
        markers.push(format!(
            "[partial: {} of {} nodes shown (token budget); call docmem_structure(\"{start}\") to see the omitted subtrees]",
            expansion.nodes.len(),
            expansion.total
        ));
    }
    let body = node_blocks(&expansion.nodes);
    if markers.is_empty() {
        return body;
    }
    format!("{}\n\n{body}", markers.join("\n"))
}

/// Depth comes from parent links: an expansion never holds a node without its parent.
fn node_blocks(nodes: &[Node]) -> String {
    let mut depths: HashMap<&str, usize> = HashMap::new();
    let mut blocks = Vec::new();
    for node in nodes {
        let depth = node.parent_id.as_deref().and_then(|p| depths.get(p)).map_or(0, |d| d + 1);
        depths.insert(&node.id, depth);
        blocks.push(format!("{}{}\n{}", "  ".repeat(depth), metadata_line(node), node.text));
    }
    blocks.join("\n\n")
}

/// A chat child as messages: a message node as one message, a summary node as a tool-call
/// pair, anything else as nothing.
fn chat_messages(node: &Node) -> Vec<Value> {
    if node.is_summary() {
        return summary_messages(node);
    }
    let is_message = node.context_type == MESSAGE_CONTEXT_TYPE && node.context_name == ROLE_CONTEXT_NAME;
    let known_role = ["user", "assistant", "tool"].contains(&node.context_value.as_str());
    if !(is_message && known_role) {
        return Vec::new();
    }
    vec![json!({ "role": node.context_value, "content": node.text })]
}

fn summary_messages(node: &Node) -> Vec<Value> {
    let call_id = format!("call_{}", node.id);
    vec![
        json!({
            "role": "assistant",
            "tool_calls": [{ "id": call_id, "type": "function", "function": { "name": "summary", "arguments": "{}" } }],
        }),
        json!({
            "role": "tool",
            "tool_call_id": call_id,
            "name": "summary",
            "content": json!({ "text": node.text }).to_string(),
        }),
    ]
}
