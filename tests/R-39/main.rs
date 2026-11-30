//! R-39 TOML import: files the JavaScript exporter wrote load with their colons and
//! whitespace intact, faulty files change nothing, and taken ids are resolved.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use std::path::PathBuf;

use common::*;
use faihelpers::*;

fn repo_file(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("toml").join(name)
}

/// A task docmem as the JavaScript exporter writes one.
const TASKS: &str = r#"[tasks]
parent-node-id=
context="task_list:tasks:2026-09-13T23:35:40.026Z"
content=""

[zwyrtk85]
parent-node-id=tasks
context="task::"
content="""
{status=queued}
  indented line kept
# a heading, not a comment
[not-a-section]

last line   
"""

[athz3bcj]
parent-node-id=tasks
context="task::"
content="one line with a colon: here""#;

#[test]
fn a_context_value_keeps_its_colons() {
    let mut store = memory_store();
    store.import_toml(TASKS).unwrap();
    let root = store.require("tasks").unwrap();
    assert_eq!(root.context(), Context::new("task_list", "tasks", "2026-09-13T23:35:40.026Z"));
}

#[test]
fn block_content_is_read_whole_with_its_whitespace() {
    let mut store = memory_store();
    store.import_toml(TASKS).unwrap();
    let text = store.require("zwyrtk85").unwrap().text;
    assert_eq!(
        text,
        "{status=queued}\n  indented line kept\n# a heading, not a comment\n[not-a-section]\n\nlast line   "
    );
    assert_eq!(store.require("athz3bcj").unwrap().text, "one line with a colon: here");
}

#[test]
fn faulty_files_are_refused_with_nothing_imported_or_deleted() {
    let (mut store, raw, _) = file_store("r39_faulty");
    build_tree(&mut store, "doc", "kept\n  also kept\n");
    let before = snapshot(&raw);
    let root = "[doc]\nparent-node-id=\ncontext=\"root:purpose:document\"\ncontent=\"\"\n\n";
    type Expect = fn(&StoreError) -> bool;
    let faulty: [(&str, String, Expect); 9] = [
        ("orphan", format!("{root}[a]\nparent-node-id=nowhere\ncontext=\"note::\"\ncontent=\"x\""), |e| matches!(e, StoreError::OrphanNode { .. })),
        ("two roots", format!("{root}[a]\nparent-node-id=\ncontext=\"note::\"\ncontent=\"x\""), |e| matches!(e, StoreError::MultipleRoots { .. })),
        ("duplicate id", format!("{root}[a]\nparent-node-id=doc\ncontext=\"note::\"\n\n[a]\nparent-node-id=doc\ncontext=\"note::\""), |e| matches!(e, StoreError::DuplicateId { .. })),
        ("missing context", format!("{root}[a]\nparent-node-id=doc\ncontent=\"x\""), |e| matches!(e, StoreError::MissingContext { .. })),
        ("one colon", format!("{root}[a]\nparent-node-id=doc\ncontext=\"note:x\"\ncontent=\"x\""), |e| matches!(e, StoreError::MalformedContext { .. })),
        ("readonly=2", format!("{root}[a]\nparent-node-id=doc\ncontext=\"note::\"\nreadonly=2"), |e| matches!(e, StoreError::BadReadonly { .. })),
        ("cycle", format!("{root}[a]\nparent-node-id=b\ncontext=\"note::\"\n\n[b]\nparent-node-id=a\ncontext=\"note::\""), |e| matches!(e, StoreError::Unreachable { .. })),
        ("unterminated", format!("{root}[a]\nparent-node-id=doc\ncontext=\"note::\"\ncontent=\"\"\"\nnever closed"), |e| matches!(e, StoreError::UnterminatedString { .. })),
        ("empty", String::new(), |e| matches!(e, StoreError::NoSections)),
    ];
    for (name, text, expect) in &faulty {
        let err = store.import_toml(text).unwrap_err();
        assert!(expect(&err), "{name} refused for the wrong reason: {err:?}");
        assert_eq!(snapshot(&raw), before, "{name} changed the store");
    }
}

#[test]
fn an_existing_docmem_with_the_root_id_is_replaced() {
    let mut store = memory_store();
    let tree = build_tree(&mut store, "tasks", "old task\n  old child\n");
    store.import_toml(TASKS).unwrap();
    assert!(store.find(&tree.id("old task")).unwrap().is_none());
    assert!(store.find(&tree.id("old child")).unwrap().is_none());
    assert_eq!(child_ids(&store, "tasks"), ["zwyrtk85", "athz3bcj"]);
}

#[test]
fn a_root_id_held_by_an_interior_node_is_refused() {
    let (mut store, raw, _) = file_store("r39_root_taken");
    docmem(&mut store, "doc");
    let child = append(&mut store, "doc", "x");
    let before = snapshot(&raw);
    let text = format!("[{}]\nparent-node-id=\ncontext=\"root:purpose:document\"\ncontent=\"\"", child.id);
    let err = store.import_toml(&text).unwrap_err();
    assert!(matches!(err, StoreError::NotRoot { .. }), "{err:?}");
    assert_eq!(snapshot(&raw), before);
}

#[test]
fn a_colliding_interior_id_gets_a_new_id_and_keeps_its_children() {
    let mut store = memory_store();
    store.import_toml(TASKS).unwrap();
    let other = store.nodes("tasks").unwrap();
    let copy = TASKS.replace("[tasks]", "[copy]").replace("parent-node-id=tasks", "parent-node-id=copy")
        + "\n\n[child]\nparent-node-id=zwyrtk85\ncontext=\"note::\"\ncontent=\"under the collider\"";
    store.import_toml(&copy).unwrap();
    let children = store.children("copy").unwrap();
    assert_eq!(children.len(), 2);
    assert!(children.iter().all(|c| c.id != "zwyrtk85" && c.id != "athz3bcj"));
    assert_eq!(texts(&store.children(&children[0].id).unwrap()), ["under the collider"]);
    assert_eq!(store.nodes("tasks").unwrap(), other);
}

#[test]
fn siblings_are_ordered_by_file_position_wherever_their_parent_appears() {
    let mut store = memory_store();
    let text = "[doc]\nparent-node-id=\ncontext=\"root:purpose:document\"\n\n\
                [first]\nparent-node-id=a\ncontext=\"note::\"\n\n\
                [a]\nparent-node-id=doc\ncontext=\"note::\"\n\n\
                [second]\nparent-node-id=a\ncontext=\"note::\"";
    store.import_toml(text).unwrap();
    assert_eq!(child_ids(&store, "a"), ["first", "second"]);
}

#[test]
fn a_dump_imports_every_docmem_and_a_header_inside_content_does_not_split_it() {
    let mut store = memory_store();
    let dump = "# docmem one\n[one]\nparent-node-id=\ncontext=\"root:purpose:document\"\n\n\
                [n1]\nparent-node-id=one\ncontext=\"note::\"\ncontent=\"\"\"\n# docmem fake\n\"\"\"\n\n\
                # docmem two\n[two]\nparent-node-id=\ncontext=\"root:purpose:document\"";
    assert_eq!(store.import_dump(dump).unwrap(), ["one", "two"]);
    assert_eq!(store.require("n1").unwrap().text, "# docmem fake");
}

#[test]
fn a_dump_with_one_faulty_docmem_imports_nothing() {
    let (mut store, raw, _) = file_store("r39_dump_faulty");
    let before = snapshot(&raw);
    let dump = "# docmem one\n[one]\nparent-node-id=\ncontext=\"root:purpose:document\"\n\n\
                # docmem two\n[two]\nparent-node-id=\ncontext=\"root:purpose:document\"\nreadonly=yes";
    assert!(store.import_dump(dump).is_err());
    assert_eq!(snapshot(&raw), before);
}

/// The house-style docmem, a file the JavaScript exporter wrote.
#[test]
fn house_style_imports_and_re_exports_to_identical_text() {
    let text = std::fs::read_to_string(repo_file("house-style.toml")).unwrap();
    let mut store = memory_store();
    let root = store.import_toml(&text).unwrap();
    assert_eq!(store.export_toml(&root).unwrap(), text);
}

/// A local dump of a browser session; it is not tracked, so the test passes when it is absent.
#[test]
fn the_local_dump_imports_every_root_including_task_and_chat_roots() {
    let Ok(text) = std::fs::read_to_string(repo_file("dump.toml")) else {
        return;
    };
    let headers: Vec<String> = text.lines().filter_map(|l| l.strip_prefix("# docmem ")).map(str::to_string).collect();
    let mut store = memory_store();
    assert_eq!(store.import_dump(&text).unwrap(), headers);
    let roots: Vec<String> = store.roots().unwrap().into_iter().map(|r| r.id).collect();
    assert_eq!(roots, headers);
}
