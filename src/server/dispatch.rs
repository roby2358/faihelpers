//! The command table: every interface command by name, with its argument decoding and its
//! handler. A command re-checks its own legality; an illegal one changes nothing.

use std::collections::HashMap;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};
use serde_json::{json, Value};

use super::protocol::{error_text, node_json, nodes_json, state_name, task_node_json};
use super::Server;
use crate::commands::{mode, search_mode};
use crate::harness::{is_task, is_task_docmem};
use crate::model::ModelSource;
use crate::node::{Context, Node};
use crate::persist::TextMode;
use crate::seed::SEEDS;
use crate::store::Store;
use crate::supervisor::{Direction, HarnessState};

type Outcome = Result<Value, String>;

/// A command's argument decoding and handler, behind one signature.
pub type Handler<S> = Box<dyn Fn(&Server<S>, Value) -> Outcome + Send + Sync>;

/// A table entry: args are decoded into A before run sees them; a decoding failure is an
/// error reply naming the command.
fn command<S: ModelSource, A: DeserializeOwned + 'static>(
    name: &'static str,
    run: fn(&Server<S>, A) -> Outcome,
) -> (&'static str, Handler<S>) {
    let handler: Handler<S> = Box::new(move |server, args| {
        let args: A = serde_json::from_value(args).map_err(|e| format!("{name}: bad args: {e}"))?;
        run(server, args)
    });
    (name, handler)
}

pub fn table<S: ModelSource>() -> HashMap<&'static str, Handler<S>> {
    HashMap::from([
        command("roots.list", roots_list::<S>),
        command("tree.get", tree_get::<S>),
        command("node.get", node_get::<S>),
        command("docmem.expand", docmem_expand::<S>),
        command("docmem.serialize", docmem_serialize::<S>),
        command("docmem.structure", docmem_structure::<S>),
        command("docmem.search", docmem_search::<S>),
        command("docmem.create", docmem_create::<S>),
        command("docmem.delete", docmem_delete::<S>),
        command("node.create", node_create::<S>),
        command("node.update_content", node_update_content::<S>),
        command("node.update_context", node_update_context::<S>),
        command("node.delete", node_delete::<S>),
        command("node.move", node_move::<S>),
        command("node.copy", node_copy::<S>),
        command("node.add_summary", node_add_summary::<S>),
        command("toml.export", toml_export::<S>),
        command("toml.export_all", toml_export_all::<S>),
        command("toml.import", toml_import::<S>),
        command("text.import", text_import::<S>),
        command("seed.list", seed_list::<S>),
        command("seed.reseed", seed_reseed::<S>),
        command("chat.start", chat_start::<S>),
        command("chat.send", chat_send::<S>),
        command("chat.continue", chat_continue::<S>),
        command("chat.stop", chat_stop::<S>),
        command("chat.transcript", chat_transcript::<S>),
        command("chat.status", chat_status::<S>),
        command("tasks.create", tasks_create::<S>),
        command("tasks.start", tasks_start::<S>),
        command("tasks.stop", tasks_stop::<S>),
        command("tasks.add", tasks_add::<S>),
        command("tasks.edit", tasks_edit::<S>),
        command("tasks.requeue", tasks_requeue::<S>),
        command("tasks.move", tasks_move::<S>),
        command("tasks.delete", tasks_delete::<S>),
        command("tasks.tree", tasks_tree::<S>),
        command("tasks.status", tasks_status::<S>),
        command("tasks.log", tasks_log::<S>),
    ])
}

// ─── Arguments ──────────────────────────────────────────────────────────────

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NoArgs {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Id {
    id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Root {
    root: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Expand {
    id: String,
    max_tokens: i64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Search {
    id: String,
    pattern: String,
    mode: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NodeCreate {
    mode: String,
    anchor: String,
    context_type: String,
    context_name: String,
    context_value: String,
    text: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IdText {
    id: String,
    text: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateContext {
    id: String,
    context_type: String,
    context_name: String,
    context_value: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Relocate {
    mode: String,
    id: String,
    target: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AddSummary {
    context_type: String,
    context_name: String,
    context_value: String,
    text: String,
    start: String,
    end: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Text {
    text: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TextImport {
    name: String,
    text: String,
    mode: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Model {
    model: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TasksStart {
    root: String,
    model: String,
    /// Required, and null for no budget.
    #[serde(deserialize_with = "nullable")]
    budget: Option<u64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TasksAdd {
    root: String,
    text: String,
    lens: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TaskMove {
    id: String,
    direction: String,
}

/// A field that must be present and may be null (serde would otherwise let it be missing).
fn nullable<'de, D: Deserializer<'de>, T: Deserialize<'de>>(deserializer: D) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(deserializer)
}

const TEXT_MODES: &[(&str, TextMode)] = &[("lines", TextMode::Lines), ("paragraphs", TextMode::Paragraphs)];
const DIRECTIONS: &[(&str, Direction)] = &[("up", Direction::Up), ("down", Direction::Down)];

/// The value a name stands for in a small table of names.
fn named<T: Copy>(table: &[(&str, T)], what: &str, name: &str) -> Result<T, String> {
    table.iter().find(|(n, _)| *n == name).map(|(_, v)| *v).ok_or_else(|| {
        let names: Vec<&str> = table.iter().map(|(n, _)| *n).collect();
        format!("{what} must be one of {}, got: {name}", names.join(", "))
    })
}

// ─── Legality shared by several commands ────────────────────────────────────

impl<S: ModelSource> Server<S> {
    /// A hand edit through node.* to a task node is refused while its docmem's harness is started.
    fn check_node_edit(&self, store: &Store, node: &Node) -> Result<(), String> {
        if is_task(node) {
            self.supervisor.check_hand_edit(store, &node.id)?;
        }
        Ok(())
    }

    /// Deleting the task docmem whose harness is started is refused.
    fn check_docmem_delete(&self, root_id: &str) -> Result<(), String> {
        let status = self.supervisor.status();
        if status.state == HarnessState::Started && status.root.as_deref() == Some(root_id) {
            return Err("stop the harness before deleting its task docmem".to_string());
        }
        Ok(())
    }
}

fn require_root(store: &Store, id: &str) -> Result<Node, String> {
    let node = store.require(id).map_err(error_text)?;
    if node.parent_id.is_some() {
        return Err(format!("{id} is not a root"));
    }
    Ok(node)
}

// ─── Reading ────────────────────────────────────────────────────────────────

fn roots_list<S: ModelSource>(server: &Server<S>, _: NoArgs) -> Outcome {
    Ok(nodes_json(&server.lock_memory().store.roots().map_err(error_text)?))
}

fn tree_get<S: ModelSource>(server: &Server<S>, args: Root) -> Outcome {
    let memory = server.lock_memory();
    require_root(&memory.store, &args.root)?;
    Ok(nodes_json(&memory.store.nodes(&args.root).map_err(error_text)?))
}

fn node_get<S: ModelSource>(server: &Server<S>, args: Id) -> Outcome {
    let node = server.lock_memory().store.find(&args.id).map_err(error_text)?;
    Ok(node.as_ref().map_or(Value::Null, node_json))
}

fn docmem_expand<S: ModelSource>(server: &Server<S>, args: Expand) -> Outcome {
    let expansion = server.lock_memory().store.expand_to_length(&args.id, args.max_tokens).map_err(error_text)?;
    Ok(json!({ "nodes": nodes_json(&expansion.nodes), "total": expansion.total }))
}

fn docmem_serialize<S: ModelSource>(server: &Server<S>, args: Id) -> Outcome {
    Ok(json!(server.lock_memory().store.serialize(&args.id).map_err(error_text)?))
}

fn docmem_structure<S: ModelSource>(server: &Server<S>, args: Id) -> Outcome {
    Ok(json!(server.lock_memory().store.structure(&args.id).map_err(error_text)?))
}

fn docmem_search<S: ModelSource>(server: &Server<S>, args: Search) -> Outcome {
    let mode = search_mode(&args.mode)?;
    let result = server.lock_memory().store.search(&args.id, mode, &args.pattern).map_err(error_text)?;
    let hits: Vec<Value> = result
        .hits
        .iter()
        .map(|hit| json!({ "node": node_json(&hit.node), "path": hit.path, "snippet": hit.snippet }))
        .collect();
    Ok(json!({ "hits": hits, "truncated": result.truncated }))
}

// ─── Docmems and nodes ──────────────────────────────────────────────────────

fn docmem_create<S: ModelSource>(server: &Server<S>, args: Id) -> Outcome {
    let context = Context::new("root", "purpose", "document");
    Ok(node_json(&server.lock_memory().store.create_root(&args.id, &context).map_err(error_text)?))
}

fn docmem_delete<S: ModelSource>(server: &Server<S>, args: Id) -> Outcome {
    let mut memory = server.lock_memory();
    require_root(&memory.store, &args.id)?;
    server.check_docmem_delete(&args.id)?;
    memory.store.delete_subtree(&args.id).map_err(error_text)?;
    Ok(Value::Null)
}

fn node_create<S: ModelSource>(server: &Server<S>, args: NodeCreate) -> Outcome {
    let placement = mode(&args.mode)?;
    let context = Context::new(&args.context_type, &args.context_name, &args.context_value);
    let node = server.lock_memory().store.create_node(placement, &args.anchor, &args.text, &context).map_err(error_text)?;
    Ok(node_json(&node))
}

fn node_update_content<S: ModelSource>(server: &Server<S>, args: IdText) -> Outcome {
    let mut memory = server.lock_memory();
    let node = memory.store.require(&args.id).map_err(error_text)?;
    server.check_node_edit(&memory.store, &node)?;
    Ok(node_json(&memory.store.update_content(&node, &args.text).map_err(error_text)?))
}

fn node_update_context<S: ModelSource>(server: &Server<S>, args: UpdateContext) -> Outcome {
    let mut memory = server.lock_memory();
    let node = memory.store.require(&args.id).map_err(error_text)?;
    server.check_node_edit(&memory.store, &node)?;
    let context = Context::new(&args.context_type, &args.context_name, &args.context_value);
    Ok(node_json(&memory.store.update_context(&node, &context).map_err(error_text)?))
}

fn node_delete<S: ModelSource>(server: &Server<S>, args: Id) -> Outcome {
    let mut memory = server.lock_memory();
    let node = memory.store.require(&args.id).map_err(error_text)?;
    server.check_node_edit(&memory.store, &node)?;
    if node.parent_id.is_none() {
        server.check_docmem_delete(&node.id)?;
    }
    memory.store.delete_subtree(&args.id).map_err(error_text)?;
    Ok(Value::Null)
}

fn node_move<S: ModelSource>(server: &Server<S>, args: Relocate) -> Outcome {
    let placement = mode(&args.mode)?;
    let mut memory = server.lock_memory();
    let node = memory.store.require(&args.id).map_err(error_text)?;
    server.check_node_edit(&memory.store, &node)?;
    Ok(node_json(&memory.store.move_node(placement, &args.id, &args.target).map_err(error_text)?))
}

fn node_copy<S: ModelSource>(server: &Server<S>, args: Relocate) -> Outcome {
    let placement = mode(&args.mode)?;
    let copy = server.lock_memory().store.copy_node(placement, &args.id, &args.target).map_err(error_text)?;
    Ok(node_json(&copy))
}

fn node_add_summary<S: ModelSource>(server: &Server<S>, args: AddSummary) -> Outcome {
    let mut memory = server.lock_memory();
    for id in [&args.start, &args.end] {
        let node = memory.store.require(id).map_err(error_text)?;
        server.check_node_edit(&memory.store, &node)?;
    }
    let context = Context::new(&args.context_type, &args.context_name, &args.context_value);
    let summary = memory.store.add_summary(&args.start, &args.end, &args.text, &context).map_err(error_text)?;
    Ok(node_json(&summary))
}

// ─── Persistence and seeds ──────────────────────────────────────────────────

fn toml_export<S: ModelSource>(server: &Server<S>, args: Root) -> Outcome {
    Ok(json!(server.lock_memory().store.export_toml(&args.root).map_err(error_text)?))
}

fn toml_export_all<S: ModelSource>(server: &Server<S>, _: NoArgs) -> Outcome {
    Ok(json!(server.lock_memory().store.export_all_toml().map_err(error_text)?))
}

fn toml_import<S: ModelSource>(server: &Server<S>, args: Text) -> Outcome {
    Ok(json!(server.lock_memory().store.import_dump(&args.text).map_err(error_text)?))
}

fn text_import<S: ModelSource>(server: &Server<S>, args: TextImport) -> Outcome {
    let mode = named(TEXT_MODES, "mode", &args.mode)?;
    Ok(json!(server.lock_memory().store.import_text(&args.name, &args.text, mode).map_err(error_text)?))
}

fn seed_list<S: ModelSource>(_server: &Server<S>, _: NoArgs) -> Outcome {
    Ok(json!(SEEDS.iter().map(|s| s.root_id).collect::<Vec<&str>>()))
}

fn seed_reseed<S: ModelSource>(server: &Server<S>, args: Id) -> Outcome {
    server.lock_memory().store.reseed(&args.id).map_err(error_text)?;
    Ok(Value::Null)
}

// ─── Chat ───────────────────────────────────────────────────────────────────

fn chat_start<S: ModelSource>(server: &Server<S>, args: Model) -> Outcome {
    server.chat_start(&args.model)
}

fn chat_send<S: ModelSource>(server: &Server<S>, args: Text) -> Outcome {
    server.chat_send(&args.text)
}

fn chat_continue<S: ModelSource>(server: &Server<S>, _: NoArgs) -> Outcome {
    server.chat_continue()
}

fn chat_stop<S: ModelSource>(server: &Server<S>, _: NoArgs) -> Outcome {
    server.chat_stop()
}

fn chat_transcript<S: ModelSource>(server: &Server<S>, _: NoArgs) -> Outcome {
    server.chat_transcript()
}

fn chat_status<S: ModelSource>(server: &Server<S>, _: NoArgs) -> Outcome {
    server.chat_status()
}

// ─── Tasks ──────────────────────────────────────────────────────────────────

fn tasks_create<S: ModelSource>(server: &Server<S>, args: Id) -> Outcome {
    Ok(node_json(&server.supervisor.create_task_docmem(&args.id)?))
}

fn tasks_start<S: ModelSource>(server: &Server<S>, args: TasksStart) -> Outcome {
    let run = server.supervisor.start(&args.root, &args.model, args.budget)?;
    server.keep_run(run);
    Ok(Value::Null)
}

fn tasks_stop<S: ModelSource>(server: &Server<S>, _: NoArgs) -> Outcome {
    server.supervisor.stop();
    Ok(Value::Null)
}

fn tasks_add<S: ModelSource>(server: &Server<S>, args: TasksAdd) -> Outcome {
    Ok(node_json(&server.supervisor.add_task(&args.root, &args.text, &args.lens)?))
}

fn tasks_edit<S: ModelSource>(server: &Server<S>, args: IdText) -> Outcome {
    Ok(node_json(&server.supervisor.edit_task(&args.id, &args.text)?))
}

fn tasks_requeue<S: ModelSource>(server: &Server<S>, args: Id) -> Outcome {
    Ok(node_json(&server.supervisor.requeue_task(&args.id)?))
}

fn tasks_move<S: ModelSource>(server: &Server<S>, args: TaskMove) -> Outcome {
    let direction = named(DIRECTIONS, "direction", &args.direction)?;
    Ok(node_json(&server.supervisor.move_task(&args.id, direction)?))
}

fn tasks_delete<S: ModelSource>(server: &Server<S>, args: Id) -> Outcome {
    server.supervisor.delete_task(&args.id)?;
    Ok(Value::Null)
}

fn tasks_tree<S: ModelSource>(server: &Server<S>, args: Root) -> Outcome {
    let memory = server.lock_memory();
    let root = require_root(&memory.store, &args.root)?;
    if !is_task_docmem(&root) {
        return Err(format!("{} is not a task docmem", args.root));
    }
    let nodes = memory.store.nodes(&args.root).map_err(error_text)?;
    Ok(Value::Array(nodes.iter().map(|n| if is_task(n) { task_node_json(n) } else { node_json(n) }).collect()))
}

fn tasks_status<S: ModelSource>(server: &Server<S>, _: NoArgs) -> Outcome {
    let status = server.supervisor.status();
    Ok(json!({
        "state": state_name(status.state),
        "root": status.root,
        "current": status.current,
        "model": status.model,
        "budget": status.budget,
        "spent": status.spent,
    }))
}

fn tasks_log<S: ModelSource>(server: &Server<S>, _: NoArgs) -> Outcome {
    let lines: Vec<Value> = server.supervisor.log_lines().iter().map(|l| json!({ "at": l.at, "line": l.line })).collect();
    Ok(Value::Array(lines))
}
