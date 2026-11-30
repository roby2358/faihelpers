//! The TOML interchange format: the project's own dialect, one section per node.
//! Writing and reading text only; the store side is in the parent module.

use crate::error::{Result, StoreError};
use crate::node::{Context, Node};

const TRIPLE: &str = "\"\"\"";
const ESCAPED_TRIPLE: &str = "\\\"\"\"";
const DUMP_HEADER: &str = "# docmem ";

/// One node as read from a file, before it has a place in the store.
#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    pub id: String,
    pub parent_id: Option<String>,
    pub context: Context,
    pub text: String,
    pub readonly: bool,
}

/// The sections of a docmem, in preorder, separated by blank lines.
pub fn write_docmem(nodes: &[Node]) -> String {
    nodes.iter().map(write_section).collect::<Vec<_>>().join("\n\n")
}

/// Each docmem's sections led by a comment naming its root, separated by blank lines.
pub fn write_dump(docmems: &[(String, String)]) -> String {
    docmems
        .iter()
        .map(|(root_id, toml)| format!("{DUMP_HEADER}{root_id}\n{toml}"))
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn write_section(node: &Node) -> String {
    let mut lines = vec![
        format!("[{}]", write_key(&node.id)),
        format!("parent-node-id={}", node.parent_id.as_deref().map(write_key).unwrap_or_default()),
        format!(
            "context=\"{}\"",
            escape_line(&format!("{}:{}:{}", node.context_type, node.context_name, node.context_value))
        ),
        format!("content={}", write_content(&node.text)),
    ];
    if node.readonly {
        lines.push("readonly=1".to_string());
    }
    lines.join("\n")
}

/// Bare when made only of letters, digits, '_' and '-'; otherwise double-quoted.
fn write_key(id: &str) -> String {
    let bare = !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if bare {
        return id.to_string();
    }
    format!("\"{}\"", id.replace('"', "\\\""))
}

/// Triple-quoted when the text holds a newline, a quote or a backslash; otherwise one line.
fn write_content(text: &str) -> String {
    if text.contains(['\n', '"', '\\']) {
        return format!("{TRIPLE}\n{}\n{TRIPLE}", text.replace(TRIPLE, ESCAPED_TRIPLE));
    }
    format!("\"{text}\"")
}

fn escape_line(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

/// A section as written, before its fields are checked.
struct Raw {
    line: usize,
    id: String,
    parent_id: Option<String>,
    context: Option<String>,
    content: Option<String>,
    readonly: Option<String>,
}

/// The sections of a text in file order, in groups: a "# docmem <id>" comment outside
/// content starts a new group. Text with no such comment is one group.
pub fn parse(text: &str) -> Result<Vec<Vec<Section>>> {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut groups: Vec<Vec<Raw>> = vec![Vec::new()];
    let mut i = 0;
    while i < lines.len() {
        let line_number = i + 1;
        let trimmed = lines[i].trim();
        i += 1;
        if trimmed.starts_with(DUMP_HEADER) {
            groups.push(Vec::new());
            continue;
        }
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let group = groups.last_mut().expect("there is always a group");
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            group.push(Raw::new(line_number, read_key(trimmed[1..trimmed.len() - 1].trim())));
            continue;
        }
        // Lines before the first section, and lines that are not key=value, are ignored.
        let (Some(raw), Some((key, value))) = (group.last_mut(), trimmed.split_once('=')) else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "parent-node-id" => raw.parent_id = (!value.is_empty()).then(|| read_key(value)),
            "context" => raw.context = Some(read_value(value)),
            "content" => raw.content = Some(read_content(value, &lines, &mut i, line_number)?),
            "readonly" => raw.readonly = Some(value.to_string()),
            _ => {}
        }
    }
    groups
        .into_iter()
        .filter(|g| !g.is_empty())
        .map(|g| g.into_iter().map(Raw::check).collect())
        .collect()
}

impl Raw {
    fn new(line: usize, id: String) -> Raw {
        Raw { line, id, parent_id: None, context: None, content: None, readonly: None }
    }

    fn check(self) -> Result<Section> {
        if self.id.is_empty() {
            return Err(StoreError::MissingSectionId { line: self.line });
        }
        let id = self.id;
        let context = self.context.ok_or_else(|| StoreError::MissingContext { id: id.clone() })?;
        let parts: Vec<&str> = context.splitn(3, ':').collect();
        let [context_type, context_name, context_value] = parts[..] else {
            return Err(StoreError::MalformedContext { id, context });
        };
        let context = Context::new(context_type, context_name, context_value);
        let readonly = match self.readonly.as_deref() {
            None | Some("0") => false,
            Some("1") => true,
            Some(other) => return Err(StoreError::BadReadonly { id, value: other.to_string() }),
        };
        let text = self.content.unwrap_or_default();
        Ok(Section { id, parent_id: self.parent_id, context, text, readonly })
    }
}

/// A section name or parent id: bare, or double-quoted with \" for a quote.
fn read_key(key: &str) -> String {
    match quoted_interior(key) {
        Some(inner) => inner.replace("\\\"", "\""),
        None => key.to_string(),
    }
}

/// A one-line value: double-quoted with \" and \\ escapes, or bare.
fn read_value(value: &str) -> String {
    let Some(inner) = quoted_interior(value) else {
        return value.to_string();
    };
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars().peekable();
    while let Some(c) = chars.next() {
        let escaped = c == '\\' && matches!(chars.peek(), Some('\\') | Some('"'));
        out.push(if escaped { chars.next().expect("peeked") } else { c });
    }
    out
}

fn quoted_interior(s: &str) -> Option<&str> {
    (s.len() >= 2 && s.starts_with('"') && s.ends_with('"')).then(|| &s[1..s.len() - 1])
}

/// Content in one of three forms: "text", """text""" on one line, or a triple-quoted block
/// whose every line is content until a line holding only """. Advances `next` past a block.
fn read_content(value: &str, lines: &[&str], next: &mut usize, line_number: usize) -> Result<String> {
    let Some(rest) = value.strip_prefix(TRIPLE) else {
        return Ok(read_value(value));
    };
    if let Some(one_line) = rest.strip_suffix(TRIPLE) {
        return Ok(one_line.replace(ESCAPED_TRIPLE, TRIPLE));
    }
    let mut body: Vec<&str> = Vec::new();
    if !rest.is_empty() {
        body.push(rest);
    }
    while *next < lines.len() {
        let line = lines[*next];
        *next += 1;
        if line.trim() == TRIPLE {
            return Ok(body.join("\n").replace(ESCAPED_TRIPLE, TRIPLE));
        }
        body.push(line);
    }
    Err(StoreError::UnterminatedString { line: line_number })
}
