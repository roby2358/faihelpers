//! The agent command layer: every command a model can call, the two routers that
//! dispatch them, and the `last` reference scoped to one response.

use std::collections::BTreeSet;

use serde::Serialize;

use crate::error::StoreError;
use crate::focus::FocusRegistry;
use crate::node::{metadata_line, Context, Node, RESERVED_ID};
use crate::pytool::Call;
use crate::search::{SearchMode, SearchResult};
use crate::store::{Placement, Store};

/// The longest context field, or docmem_create root id, an agent command accepts.
pub const CONTEXT_FIELD_MAX: usize = 24;

/// The context of a root made by docmem_create.
const CREATED_ROOT_CONTEXT: (&str, &str, &str) = ("root", "purpose", "document");

/// How a run-ending command ends the run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Terminate {
    Suspend,
    Finish,
}

impl Terminate {
    pub fn name(self) -> &'static str {
        match self {
            Terminate::Suspend => "suspend",
            Terminate::Finish => "finish",
        }
    }
}

/// What a command hands back. On failure, result is a bare message the caller labels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandResult {
    pub success: bool,
    pub result: String,
    /// Set by commands that move the `last` reference.
    pub last_id: Option<String>,
    /// Set only by suspend and finish in a task run.
    pub terminate: Option<Terminate>,
    pub summary: Option<String>,
    /// Set by docmem_create on success: the root id it created, after trimming.
    pub created_root: Option<String>,
}

impl CommandResult {
    pub fn ok(result: String) -> CommandResult {
        CommandResult { success: true, result, last_id: None, terminate: None, summary: None, created_root: None }
    }

    pub fn fail(result: String) -> CommandResult {
        CommandResult { success: false, ..CommandResult::ok(result) }
    }

    fn placing(result: String, last_id: &str) -> CommandResult {
        CommandResult { last_id: Some(last_id.to_string()), ..CommandResult::ok(result) }
    }
}

/// What a docmem or system command works on.
pub struct Workspace<'a> {
    pub store: &'a mut Store,
    pub focus: &'a mut FocusRegistry,
}

/// The store and focus registry together, as a run shares them behind a lock.
pub struct Memory {
    pub store: Store,
    pub focus: FocusRegistry,
}

impl Memory {
    pub fn new(store: Store) -> Memory {
        Memory { store, focus: FocusRegistry::new() }
    }

    pub fn workspace(&mut self) -> Workspace<'_> {
        Workspace { store: &mut self.store, focus: &mut self.focus }
    }
}

/// A command that fails returns its bare message as the error.
type Outcome = Result<CommandResult, String>;

/// One dispatchable command: the argument positions that take a node id (where `last`
/// resolves), the arguments it requires, the usage its arity error shows, and its handler.
struct Command {
    name: &'static str,
    node_id_args: &'static [usize],
    required: usize,
    usage: &'static str,
    run: fn(&mut Workspace, &[String]) -> Outcome,
}

const COMMANDS: &[Command] = &[
    Command { name: "docmem_create", node_id_args: &[], required: 1, usage: "<root_id>", run: create },
    Command {
        name: "docmem_create_node",
        node_id_args: &[1],
        required: 5,
        usage: "<mode> <node_id> <context_type> <context_name> <context_value> [<content>]",
        run: create_node,
    },
    Command { name: "docmem_update_content", node_id_args: &[0], required: 1, usage: "<node_id> [<content>]", run: update_content },
    Command {
        name: "docmem_update_context",
        node_id_args: &[0],
        required: 4,
        usage: "<node_id> <context_type> <context_name> <context_value>",
        run: update_context,
    },
    Command { name: "docmem_delete", node_id_args: &[0], required: 1, usage: "<node_id>", run: delete },
    Command { name: "docmem_structure", node_id_args: &[0], required: 1, usage: "<node_id>", run: structure },
    Command { name: "docmem_search", node_id_args: &[0], required: 2, usage: "<node_id> <pattern> [<mode>]", run: search },
    Command { name: "docmem_focus", node_id_args: &[0, 1], required: 2, usage: "<root_node_id> <node_id>", run: focus },
    Command {
        name: "docmem_add_summary",
        node_id_args: &[4, 5],
        required: 6,
        usage: "<context_type> <context_name> <context_value> <content> <start_node_id> <end_node_id>",
        run: add_summary,
    },
    Command { name: "docmem_move_node", node_id_args: &[1, 2], required: 3, usage: "<mode> <node_id> <target_id>", run: move_node },
    Command { name: "docmem_copy_node", node_id_args: &[1, 2], required: 3, usage: "<mode> <node_id> <target_id>", run: copy_node },
    Command { name: "docmem_get_all_roots", node_id_args: &[], required: 0, usage: "", run: get_all_roots },
    Command { name: "hello_world", node_id_args: &[], required: 0, usage: "", run: hello_world },
];

/// The run-ending commands, handled by the router itself; their meaning depends on the router.
type Terminator = (&'static str, fn(&[String]) -> CommandResult);

const TASK_TERMINATORS: &[Terminator] = &[("suspend", suspend_in_task), ("finish", finish_in_task)];
const CHAT_TERMINATORS: &[Terminator] = &[("suspend", no_op_outside_task), ("finish", no_op_outside_task)];

/// Every name a router dispatches.
pub fn known_commands() -> BTreeSet<&'static str> {
    COMMANDS.iter().map(|c| c.name).chain(TASK_TERMINATORS.iter().map(|t| t.0)).collect()
}

/// The names a router dispatches, comma-separated, as unknown-command errors list them.
pub fn available() -> String {
    known_commands().into_iter().collect::<Vec<_>>().join(", ")
}

/// Dispatches calls and holds the `last` reference for the current response.
pub struct Router {
    terminators: &'static [Terminator],
    last_id: Option<String>,
}

impl Router {
    /// suspend and finish end the run.
    pub fn task() -> Router {
        Router { terminators: TASK_TERMINATORS, last_id: None }
    }

    /// suspend and finish fail with "no-op outside a task run".
    pub fn chat() -> Router {
        Router { terminators: CHAT_TERMINATORS, last_id: None }
    }

    pub fn is_known(&self, name: &str) -> bool {
        self.terminators.iter().any(|t| t.0 == name) || COMMANDS.iter().any(|c| c.name == name)
    }

    /// Clears the `last` reference; called before the calls of each response.
    pub fn begin_response(&mut self) {
        self.last_id = None;
    }

    pub fn run(&mut self, workspace: &mut Workspace, call: &Call) -> CommandResult {
        if let Some((_, terminate)) = self.terminators.iter().find(|t| t.0 == call.name) {
            return terminate(&call.args);
        }
        let Some(command) = COMMANDS.iter().find(|c| c.name == call.name) else {
            return CommandResult::fail(format!("unknown command. Available: {}", available()));
        };
        let result = self.execute(command, workspace, &call.args).unwrap_or_else(CommandResult::fail);
        if result.success && result.last_id.is_some() {
            self.last_id = result.last_id.clone();
        }
        result
    }

    fn execute(&self, command: &Command, workspace: &mut Workspace, raw_args: &[String]) -> Outcome {
        let args = self.resolve_last(command, raw_args)?;
        if args.len() < command.required {
            return Err(format!("{} requires {}", command.name, command.usage));
        }
        (command.run)(workspace, &args)
    }

    fn resolve_last(&self, command: &Command, raw_args: &[String]) -> Result<Vec<String>, String> {
        let mut args = raw_args.to_vec();
        for &i in command.node_id_args {
            if args.get(i).map(String::as_str) != Some(RESERVED_ID) {
                continue;
            }
            let last_id = self.last_id.as_ref().ok_or_else(|| {
                format!("no {RESERVED_ID} node in this response: nothing has been placed or updated yet")
            })?;
            args[i] = last_id.clone();
        }
        Ok(args)
    }
}

// ─── Terminators ────────────────────────────────────────────────────────────

fn suspend_in_task(_args: &[String]) -> CommandResult {
    CommandResult { terminate: Some(Terminate::Suspend), ..CommandResult::ok("suspend: run suspended".to_string()) }
}

fn finish_in_task(args: &[String]) -> CommandResult {
    let summary = args.join(" ").trim_matches('\n').to_string();
    if summary.is_empty() {
        return CommandResult::fail("requires a summary".to_string());
    }
    CommandResult {
        terminate: Some(Terminate::Finish),
        summary: Some(summary),
        ..CommandResult::ok("finish: task finished".to_string())
    }
}

fn no_op_outside_task(_args: &[String]) -> CommandResult {
    CommandResult::fail("no-op outside a task run".to_string())
}

// ─── Argument checks ────────────────────────────────────────────────────────

/// A placement mode, worded as each command reports it.
struct Mode {
    name: &'static str,
    placement: Placement,
}

const MODES: &[Mode] = &[
    Mode { name: "append-child", placement: Placement::AppendChild },
    Mode { name: "before", placement: Placement::Before },
    Mode { name: "after", placement: Placement::After },
];

pub fn mode(name: &str) -> Result<Placement, String> {
    MODES
        .iter()
        .find(|m| m.name == name)
        .map(|m| m.placement)
        .ok_or_else(|| "Mode must be append-child, before, or after".to_string())
}

const SEARCH_MODES: &[(&str, SearchMode)] =
    &[("literal", SearchMode::Literal), ("wildcard", SearchMode::Wildcard), ("regex", SearchMode::Regex)];

pub fn search_mode(name: &str) -> Result<SearchMode, String> {
    SEARCH_MODES.iter().find(|m| m.0 == name).map(|m| m.1).ok_or_else(|| {
        let names: Vec<&str> = SEARCH_MODES.iter().map(|m| m.0).collect();
        format!("mode must be one of {}, got: {name}", names.join(", "))
    })
}

/// The field trimmed; refused when longer than CONTEXT_FIELD_MAX, or empty where not allowed.
fn field(value: &str, field_name: &str, command: &str, allow_empty: bool) -> Result<String, String> {
    let trimmed = value.trim();
    let length = trimmed.chars().count();
    let refusal = format!("{command} requires {field_name} to be a string of length 0 to {CONTEXT_FIELD_MAX}");
    if !allow_empty && length == 0 {
        return Err(refusal);
    }
    if length > CONTEXT_FIELD_MAX {
        return Err(format!("{refusal}, got length {length}"));
    }
    Ok(trimmed.to_string())
}

fn context(args: &[String], command: &str) -> Result<Context, String> {
    Ok(Context::new(
        &field(&args[0], "context_type", command, false)?,
        &field(&args[1], "context_name", command, true)?,
        &field(&args[2], "context_value", command, true)?,
    ))
}

/// An optional argument: missing and empty both read as the given value.
fn optional<'a>(args: &'a [String], i: usize, otherwise: &'a str) -> &'a str {
    args.get(i).map(String::as_str).filter(|a| !a.is_empty()).unwrap_or(otherwise)
}

fn store_error(error: StoreError) -> String {
    error.to_string()
}

/// The placement words of a result: "as last child of X", "before X", "after X".
fn placed(placement: Placement, as_child: &str, anchor: &str) -> String {
    match placement {
        Placement::AppendChild => format!("{as_child} {anchor}"),
        Placement::Before => format!("before {anchor}"),
        Placement::After => format!("after {anchor}"),
    }
}

// ─── Commands ───────────────────────────────────────────────────────────────

/// The refusal of docmem_create on an existing docmem, saying what to do instead.
pub fn create_exists_message(root_id: &str) -> String {
    format!(
        "docmem {root_id} already exists, nothing was created. \
         To add to that docmem, call docmem_create_node(\"append-child\", \"{root_id}\", ...). \
         To start a new docmem, call docmem_create with an id not in the $ System.docmem_roots() list."
    )
}

fn create(ws: &mut Workspace, args: &[String]) -> Outcome {
    let root_id = field(&args[0], "root-id", "docmem_create", false)?;
    if ws.store.find(&root_id).map_err(store_error)?.is_some_and(|n| n.parent_id.is_none()) {
        return Err(create_exists_message(&root_id));
    }
    let (t, n, v) = CREATED_ROOT_CONTEXT;
    ws.store.create_root(&root_id, &Context::new(t, n, v)).map_err(store_error)?;
    Ok(CommandResult {
        created_root: Some(root_id.clone()),
        ..CommandResult::ok(format!("docmem_create: created docmem {root_id}"))
    })
}

fn create_node(ws: &mut Workspace, args: &[String]) -> Outcome {
    let placement = mode(&args[0])?;
    let node_id = &args[1];
    let context = context(&args[2..5], "docmem_create_node")?;
    let content = optional(args, 5, "");
    let node = ws.store.create_node(placement, node_id, content, &context).map_err(store_error)?;
    let action = placed(placement, "as last child of", node_id);
    Ok(CommandResult::placing(format!("docmem_create_node: created {} {action}", node.id), &node.id))
}

fn update_content(ws: &mut Workspace, args: &[String]) -> Outcome {
    let read = ws.store.require(&args[0]).map_err(store_error)?;
    let node = ws.store.update_content(&read, optional(args, 1, "")).map_err(store_error)?;
    Ok(CommandResult::placing(format!("docmem_update_content: updated {}", node.id), &node.id))
}

fn update_context(ws: &mut Workspace, args: &[String]) -> Outcome {
    let context = context(&args[1..4], "docmem_update_context")?;
    let read = ws.store.require(&args[0]).map_err(store_error)?;
    let node = ws.store.update_context(&read, &context).map_err(store_error)?;
    Ok(CommandResult::ok(format!("docmem_update_context: updated {}", node.id)))
}

fn delete(ws: &mut Workspace, args: &[String]) -> Outcome {
    ws.store.delete_subtree(&args[0]).map_err(store_error)?;
    Ok(CommandResult::ok(format!("docmem_delete: deleted {}", args[0])))
}

fn structure(ws: &mut Workspace, args: &[String]) -> Outcome {
    let structure = ws.store.structure(&args[0]).map_err(store_error)?;
    Ok(CommandResult::ok(format!("docmem_structure:\n{structure}")))
}

fn search(ws: &mut Workspace, args: &[String]) -> Outcome {
    let mode = search_mode(optional(args, 2, "literal"))?;
    let result = ws.store.search(&args[0], mode, &args[1]).map_err(store_error)?;
    Ok(CommandResult::ok(format!("docmem_search:\n{}", format_search(&result))))
}

fn format_search(result: &SearchResult) -> String {
    if result.hits.is_empty() {
        return "(no matches)".to_string();
    }
    let mut lines = Vec::new();
    for hit in &result.hits {
        lines.push(format!("- {}", metadata_line(&hit.node)));
        lines.push(format!("  path: {}", hit.path.join(" > ")));
        lines.push(format!("  match: {}", hit.snippet.as_deref().unwrap_or("(context field)")));
    }
    if result.truncated {
        lines.push(format!(
            "[truncated: first {} matches shown; narrow the pattern or search a smaller subtree]",
            result.hits.len()
        ));
    }
    lines.join("\n")
}

fn focus(ws: &mut Workspace, args: &[String]) -> Outcome {
    let (root_node_id, node_id) = (&args[0], &args[1]);
    let Some(node) = ws.store.find(node_id).map_err(store_error)? else {
        return Err(format!("node not found: {node_id}"));
    };
    let root = ws.store.root_of(node_id).map_err(store_error)?;
    if &root.id != root_node_id {
        return Err(format!("node {node_id} does not belong to docmem {root_node_id} (its root is {})", root.id));
    }
    if node.id == root.id {
        ws.focus.clear(&root.id);
        return Ok(CommandResult::ok(format!(
            "docmem_focus: cleared, docmem {} will serialize its full tree into context",
            root.id
        )));
    }
    ws.focus.set(&root.id, &node.id);
    Ok(CommandResult::ok(format!(
        "docmem_focus: focused, docmem {root} will serialize only the subtree of {node} into context. \
         Call docmem_focus(\"{root}\", \"{root}\") to restore the full tree.",
        root = root.id,
        node = node.id
    )))
}

fn add_summary(ws: &mut Workspace, args: &[String]) -> Outcome {
    let (start_id, end_id) = (&args[4], &args[5]);
    if start_id.is_empty() || end_id.is_empty() {
        return Err("docmem_add_summary requires both start-node-id and end-node-id".to_string());
    }
    let context = context(&args[0..3], "docmem_add_summary")?;
    let node = ws.store.add_summary(start_id, end_id, &args[3], &context).map_err(store_error)?;
    Ok(CommandResult::placing(
        format!("docmem_add_summary: created summary {} over {start_id} through {end_id}", node.id),
        &node.id,
    ))
}

fn move_node(ws: &mut Workspace, args: &[String]) -> Outcome {
    let placement = mode(&args[0])?;
    let (node_id, target_id) = (&args[1], &args[2]);
    let node_root = ws.store.root_of(node_id).map_err(store_error)?;
    let target_root = ws.store.root_of(target_id).map_err(store_error)?;
    if node_root.id != target_root.id {
        return Err(format!(
            "docmem_move_node requires node-id and target-id to have the same root node. \
             You can only move nodes within a docmem. Node root: {}, Target root: {}",
            node_root.id, target_root.id
        ));
    }
    let moved = ws.store.move_node(placement, node_id, target_id).map_err(store_error)?;
    let action = placed(placement, "to last child of", target_id);
    Ok(CommandResult::placing(format!("docmem_move_node: moved {} {action}", moved.id), &moved.id))
}

fn copy_node(ws: &mut Workspace, args: &[String]) -> Outcome {
    let placement = mode(&args[0])?;
    let (node_id, target_id) = (&args[1], &args[2]);
    let copy = ws.store.copy_node(placement, node_id, target_id).map_err(store_error)?;
    let action = placed(placement, "as last child of", target_id);
    Ok(CommandResult::placing(format!("docmem_copy_node: created {} {action}, a copy of {node_id}", copy.id), &copy.id))
}

/// A root as docmem_get_all_roots shows it, keys in the order the model has always seen.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RootJson {
    id: String,
    parent_id: Option<String>,
    text: String,
    order: serde_json::Value,
    token_count: i64,
    created_at: String,
    updated_at: String,
    context_type: String,
    context_name: String,
    context_value: String,
    readonly: i64,
}

impl RootJson {
    fn of(node: Node) -> RootJson {
        RootJson {
            order: json_number(node.order_value),
            readonly: node.readonly as i64,
            id: node.id,
            parent_id: node.parent_id,
            text: node.text,
            token_count: node.token_count,
            created_at: node.created_at,
            updated_at: node.updated_at,
            context_type: node.context_type,
            context_name: node.context_name,
            context_value: node.context_value,
        }
    }
}

/// A number as JavaScript writes it: whole values carry no fraction.
fn json_number(value: f64) -> serde_json::Value {
    let whole = value.fract() == 0.0 && value.abs() < 9_007_199_254_740_992.0;
    if whole {
        return serde_json::Value::from(value as i64);
    }
    serde_json::Value::from(value)
}

fn get_all_roots(ws: &mut Workspace, _args: &[String]) -> Outcome {
    let roots: Vec<RootJson> = ws.store.roots().map_err(store_error)?.into_iter().map(RootJson::of).collect();
    let json = serde_json::to_string_pretty(&roots).map_err(|e| e.to_string())?;
    Ok(CommandResult::ok(format!("docmem_get_all_roots:\n{json}")))
}

fn hello_world(_ws: &mut Workspace, _args: &[String]) -> Outcome {
    Ok(CommandResult::ok("hello_world: Hello, World!".to_string()))
}
