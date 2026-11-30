//! R-63 Agent commands: success texts exactly as tabled, led by the command name; usage
//! and mode errors; every command the browser router knew is dispatched.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use std::collections::BTreeSet;

use common::*;
use faihelpers::clock::iso_from_millis;
use faihelpers::commands::known_commands;
use faihelpers::*;

fn ok(bench: &mut Bench, name: &str, args: &[&str]) -> CommandResult {
    let result = bench.run(&mut Router::chat(), name, args);
    assert!(result.success, "{name}: {}", result.result);
    result
}

fn fail(bench: &mut Bench, name: &str, args: &[&str]) -> String {
    let result = bench.run(&mut Router::chat(), name, args);
    assert!(!result.success, "{name} should fail: {}", result.result);
    result.result
}

/// The time the step clock gives on its n-th reading.
fn stamp(n: i64) -> String {
    iso_from_millis(CLOCK_START_MS + n)
}

fn new_id(result: &CommandResult) -> String {
    result.last_id.clone().expect("the command names a node")
}

/// The names in a `new Set([...])` declared as `const <set>` in a browser source file.
fn browser_set(path: &str, set: &str) -> Vec<String> {
    let source = std::fs::read_to_string(format!("{}/browser/js/{path}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let start = source.find(&format!("const {set} = new Set([")).unwrap_or_else(|| panic!("{set} in {path}"));
    let body = &source[start..start + source[start..].find("])").unwrap()];
    body.split('\'').skip(1).step_by(2).map(str::to_string).collect()
}

#[test]
fn every_browser_command_name_is_dispatched() {
    let browser: BTreeSet<String> = browser_set("docmem_tools/docmem_commands.js", "KNOWN_DOCMEM_COMMANDS")
        .into_iter()
        .chain(browser_set("system_tools/system_commands.js", "KNOWN_SYSTEM_COMMANDS"))
        .collect();
    assert_eq!(browser.len(), 15, "{browser:?}");
    let rust: BTreeSet<String> = known_commands().into_iter().map(str::to_string).collect();
    assert_eq!(rust, browser);
    let mut bench = Bench::new();
    for name in &browser {
        let result = bench.run(&mut Router::task(), name, &[]);
        assert!(!result.result.starts_with("unknown command"), "{name} is not dispatched: {}", result.result);
    }
}

#[test]
fn an_unknown_name_sent_straight_to_the_router_lists_the_commands() {
    let available: Vec<&str> = known_commands().into_iter().collect();
    assert_eq!(fail(&mut Bench::new(), "frobnicate", &[]), format!("unknown command. Available: {}", available.join(", ")));
}

#[test]
fn docmem_create() {
    let mut bench = Bench::new();
    let result = ok(&mut bench, "docmem_create", &["notes"]);
    assert_eq!(result.result, "docmem_create: created docmem notes");
    assert_eq!(result.created_root.as_deref(), Some("notes"));
    assert_eq!(result.last_id, None);
    let root = bench.store.require("notes").unwrap();
    assert_eq!(root.context(), Context::new("root", "purpose", "document"));
}

#[test]
fn docmem_create_on_an_existing_docmem_says_how_to_add_to_it() {
    let mut bench = Bench::new();
    docmem(&mut bench.store, "notes");
    assert_eq!(
        fail(&mut bench, "docmem_create", &["notes"]),
        "docmem notes already exists, nothing was created. To add to that docmem, call \
         docmem_create_node(\"append-child\", \"notes\", ...). To start a new docmem, call docmem_create \
         with an id not in the $ System.docmem_roots() list."
    );
}

#[test]
fn docmem_create_node_in_each_mode() {
    let mut bench = Bench::new();
    docmem(&mut bench.store, "doc");
    let child = ok(&mut bench, "docmem_create_node", &["append-child", "doc", "para", "n", "v", "text"]);
    let id = new_id(&child);
    assert_eq!(child.result, format!("docmem_create_node: created {id} as last child of doc"));
    assert_eq!(bench.store.require(&id).unwrap().text, "text");
    let before = ok(&mut bench, "docmem_create_node", &["before", &id, "para", "", ""]);
    assert_eq!(before.result, format!("docmem_create_node: created {} before {id}", new_id(&before)));
    assert_eq!(bench.store.require(&new_id(&before)).unwrap().text, "");
    let after = ok(&mut bench, "docmem_create_node", &["after", &id, "para", "", "", ""]);
    assert_eq!(after.result, format!("docmem_create_node: created {} after {id}", new_id(&after)));
}

#[test]
fn docmem_update_content() {
    let mut bench = Bench::new();
    docmem(&mut bench.store, "doc");
    let node = append(&mut bench.store, "doc", "old");
    let result = ok(&mut bench, "docmem_update_content", &[&node.id, "new"]);
    assert_eq!(result.result, format!("docmem_update_content: updated {}", node.id));
    assert_eq!(bench.store.require(&node.id).unwrap().text, "new");
    ok(&mut bench, "docmem_update_content", &[&node.id]);
    assert_eq!(bench.store.require(&node.id).unwrap().text, "");
}

#[test]
fn docmem_update_context() {
    let mut bench = Bench::new();
    docmem(&mut bench.store, "doc");
    let node = append(&mut bench.store, "doc", "text");
    let result = ok(&mut bench, "docmem_update_context", &[&node.id, "scene", "act", "one"]);
    assert_eq!(result.result, format!("docmem_update_context: updated {}", node.id));
    assert_eq!(bench.store.require(&node.id).unwrap().context(), Context::new("scene", "act", "one"));
}

#[test]
fn docmem_delete() {
    let mut bench = Bench::new();
    docmem(&mut bench.store, "doc");
    let node = append(&mut bench.store, "doc", "text");
    assert_eq!(ok(&mut bench, "docmem_delete", &[&node.id]).result, format!("docmem_delete: deleted {}", node.id));
    assert!(bench.store.find(&node.id).unwrap().is_none());
}

#[test]
fn docmem_structure() {
    let mut bench = Bench::new();
    let tree = build_tree(&mut bench.store, "doc", "A\n  A1");
    let expected = format!(
        "docmem_structure:\n\
         - doc root:purpose:document {}\n\
         \x20 - {} note:: {}\n\
         \x20   - {} note:: {}",
        stamp(0),
        tree.id("A"),
        stamp(1),
        tree.id("A1"),
        stamp(2)
    );
    assert_eq!(ok(&mut bench, "docmem_structure", &["doc"]).result, expected);
}

#[test]
fn docmem_search_lists_hits_with_path_and_match() {
    let mut bench = Bench::new();
    let tree = build_tree(&mut bench.store, "doc", "A\n  the needle here :: scene:needle:x\nB :: needle:n:v");
    let (hit, ctx) = (tree.id("the needle here"), tree.id("B"));
    let expected = format!(
        "docmem_search:\n\
         - {ctx} needle:n:v {s3}\n\
         \x20 path: doc > {ctx}\n\
         \x20 match: (context field)\n\
         - {hit} scene:needle:x {s2}\n\
         \x20 path: doc > {a} > {hit}\n\
         \x20 match: the needle here",
        a = tree.id("A"),
        s2 = stamp(2),
        s3 = stamp(3)
    );
    assert_eq!(ok(&mut bench, "docmem_search", &["doc", "NEEDLE"]).result, expected);
    assert_eq!(ok(&mut bench, "docmem_search", &["doc", "needle", ""]).result, expected);
    assert_eq!(ok(&mut bench, "docmem_search", &["doc", "need*", "wildcard"]).result, expected);
    assert_eq!(ok(&mut bench, "docmem_search", &["doc", "ne+dle", "regex"]).result, expected);
}

#[test]
fn docmem_search_with_no_hits_and_with_too_many() {
    let mut bench = Bench::new();
    docmem(&mut bench.store, "doc");
    assert_eq!(ok(&mut bench, "docmem_search", &["doc", "absent"]).result, "docmem_search:\n(no matches)");
    for _ in 0..faihelpers::search::SEARCH_LIMIT + 1 {
        append(&mut bench.store, "doc", "hit");
    }
    let result = ok(&mut bench, "docmem_search", &["doc", "hit", "literal"]).result;
    assert!(result.ends_with(&format!(
        "\n[truncated: first {} matches shown; narrow the pattern or search a smaller subtree]",
        faihelpers::search::SEARCH_LIMIT
    )));
}

#[test]
fn docmem_search_with_an_unknown_mode() {
    let mut bench = Bench::new();
    docmem(&mut bench.store, "doc");
    assert_eq!(fail(&mut bench, "docmem_search", &["doc", "x", "fuzzy"]), "mode must be one of literal, wildcard, regex, got: fuzzy");
}

#[test]
fn docmem_focus_sets_and_clears() {
    let mut bench = Bench::new();
    docmem(&mut bench.store, "doc");
    let node = append(&mut bench.store, "doc", "text");
    let set = ok(&mut bench, "docmem_focus", &["doc", &node.id]);
    assert_eq!(
        set.result,
        format!(
            "docmem_focus: focused, docmem doc will serialize only the subtree of {} into context. \
             Call docmem_focus(\"doc\", \"doc\") to restore the full tree.",
            node.id
        )
    );
    assert_eq!(bench.focus.get("doc"), Some(node.id.as_str()));
    let cleared = ok(&mut bench, "docmem_focus", &["doc", "doc"]);
    assert_eq!(cleared.result, "docmem_focus: cleared, docmem doc will serialize its full tree into context");
    assert_eq!(bench.focus.get("doc"), None);
}

#[test]
fn docmem_focus_failures() {
    let mut bench = Bench::new();
    docmem(&mut bench.store, "doc");
    docmem(&mut bench.store, "other");
    let node = append(&mut bench.store, "other", "text");
    assert_eq!(fail(&mut bench, "docmem_focus", &["doc", "missing"]), "node not found: missing");
    assert_eq!(
        fail(&mut bench, "docmem_focus", &["doc", &node.id]),
        format!("node {} does not belong to docmem doc (its root is other)", node.id)
    );
}

#[test]
fn docmem_add_summary() {
    let mut bench = Bench::new();
    let tree = build_tree(&mut bench.store, "doc", "A\nB");
    let (a, b) = (tree.id("A"), tree.id("B"));
    let result = ok(&mut bench, "docmem_add_summary", &["summary", "", "", "A and B", &a, &b]);
    assert_eq!(result.result, format!("docmem_add_summary: created summary {} over {a} through {b}", new_id(&result)));
    assert_eq!(child_ids(&bench.store, &new_id(&result)), [a.clone(), b]);
    assert_eq!(
        fail(&mut bench, "docmem_add_summary", &["summary", "", "", "x", &a, ""]),
        "docmem_add_summary requires both start-node-id and end-node-id"
    );
}

#[test]
fn docmem_move_node_in_each_mode() {
    let mut bench = Bench::new();
    let tree = build_tree(&mut bench.store, "doc", "A\nB\nC");
    let (a, b, c) = (tree.id("A"), tree.id("B"), tree.id("C"));
    let child = ok(&mut bench, "docmem_move_node", &["append-child", &a, &b]);
    assert_eq!(child.result, format!("docmem_move_node: moved {a} to last child of {b}"));
    assert_eq!(child.last_id.as_deref(), Some(a.as_str()));
    let before = ok(&mut bench, "docmem_move_node", &["before", &a, &b]);
    assert_eq!(before.result, format!("docmem_move_node: moved {a} before {b}"));
    let after = ok(&mut bench, "docmem_move_node", &["after", &a, &c]);
    assert_eq!(after.result, format!("docmem_move_node: moved {a} after {c}"));
    assert_eq!(child_ids(&bench.store, "doc"), [b, c, a]);
}

/// Ported from browser/js/test_command_router.html: a move across docmems is refused.
#[test]
fn docmem_move_node_across_docmems() {
    let mut bench = Bench::new();
    docmem(&mut bench.store, "router_test");
    docmem(&mut bench.store, "router_test_other");
    let here = append(&mut bench.store, "router_test", "here");
    assert_eq!(
        fail(&mut bench, "docmem_move_node", &["append-child", &here.id, "router_test_other"]),
        "docmem_move_node requires node-id and target-id to have the same root node. You can only move nodes \
         within a docmem. Node root: router_test, Target root: router_test_other"
    );
}

#[test]
fn docmem_copy_node_in_each_mode() {
    let mut bench = Bench::new();
    let tree = build_tree(&mut bench.store, "doc", "A\nB");
    let (a, b) = (tree.id("A"), tree.id("B"));
    let child = ok(&mut bench, "docmem_copy_node", &["append-child", &a, &b]);
    assert_eq!(child.result, format!("docmem_copy_node: created {} as last child of {b}, a copy of {a}", new_id(&child)));
    let before = ok(&mut bench, "docmem_copy_node", &["before", &a, &b]);
    assert_eq!(before.result, format!("docmem_copy_node: created {} before {b}, a copy of {a}", new_id(&before)));
    let after = ok(&mut bench, "docmem_copy_node", &["after", &a, &b]);
    assert_eq!(after.result, format!("docmem_copy_node: created {} after {b}, a copy of {a}", new_id(&after)));
}

#[test]
fn docmem_get_all_roots() {
    let mut bench = Bench::new();
    docmem(&mut bench.store, "first");
    docmem(&mut bench.store, "second");
    let expected = r#"docmem_get_all_roots:
[
  {
    "id": "first",
    "parentId": null,
    "text": "",
    "order": 0,
    "tokenCount": 0,
    "createdAt": "{s0}",
    "updatedAt": "{s0}",
    "contextType": "root",
    "contextName": "purpose",
    "contextValue": "document",
    "readonly": 0
  },
  {
    "id": "second",
    "parentId": null,
    "text": "",
    "order": 0,
    "tokenCount": 0,
    "createdAt": "{s1}",
    "updatedAt": "{s1}",
    "contextType": "root",
    "contextName": "purpose",
    "contextValue": "document",
    "readonly": 0
  }
]"#;
    let expected = expected.replace("{s0}", &stamp(0)).replace("{s1}", &stamp(1));
    assert_eq!(ok(&mut bench, "docmem_get_all_roots", &[]).result, expected);
    assert_eq!(ok(&mut Bench::new(), "docmem_get_all_roots", &[]).result, "docmem_get_all_roots:\n[]");
}

#[test]
fn hello_world() {
    assert_eq!(ok(&mut Bench::new(), "hello_world", &[]).result, "hello_world: Hello, World!");
}

#[test]
fn too_few_arguments_name_the_command_and_its_usage() {
    let mut bench = Bench::new();
    let cases: &[(&str, &[&str], &str)] = &[
        ("docmem_create", &[], "docmem_create requires <root_id>"),
        (
            "docmem_create_node",
            &["append-child", "doc", "t", "n"],
            "docmem_create_node requires <mode> <node_id> <context_type> <context_name> <context_value> [<content>]",
        ),
        ("docmem_update_content", &[], "docmem_update_content requires <node_id> [<content>]"),
        (
            "docmem_update_context",
            &["x", "t", "n"],
            "docmem_update_context requires <node_id> <context_type> <context_name> <context_value>",
        ),
        ("docmem_delete", &[], "docmem_delete requires <node_id>"),
        ("docmem_structure", &[], "docmem_structure requires <node_id>"),
        ("docmem_search", &["doc"], "docmem_search requires <node_id> <pattern> [<mode>]"),
        ("docmem_focus", &["doc"], "docmem_focus requires <root_node_id> <node_id>"),
        (
            "docmem_add_summary",
            &["t", "n", "v", "c", "s"],
            "docmem_add_summary requires <context_type> <context_name> <context_value> <content> <start_node_id> <end_node_id>",
        ),
        ("docmem_move_node", &["before", "a"], "docmem_move_node requires <mode> <node_id> <target_id>"),
        ("docmem_copy_node", &["before", "a"], "docmem_copy_node requires <mode> <node_id> <target_id>"),
    ];
    for (name, args, message) in cases {
        assert_eq!(&fail(&mut bench, name, args), message);
    }
}

#[test]
fn a_bad_mode_is_refused_before_the_store_is_touched() {
    let mut bench = Bench::new();
    docmem(&mut bench.store, "doc");
    let node = append(&mut bench.store, "doc", "text");
    let cases: &[(&str, &[&str])] = &[
        ("docmem_create_node", &["inside", "doc", "t", "", ""]),
        ("docmem_move_node", &["under", &node.id, "doc"]),
        ("docmem_copy_node", &["append_child", &node.id, "doc"]),
    ];
    for (name, args) in cases {
        assert_eq!(fail(&mut bench, name, args), "Mode must be append-child, before, or after");
    }
    assert_eq!(child_ids(&bench.store, "doc"), [node.id]);
}

#[test]
fn arguments_beyond_those_listed_are_ignored() {
    let mut bench = Bench::new();
    docmem(&mut bench.store, "doc");
    let result = ok(&mut bench, "docmem_create_node", &["append-child", "doc", "t", "", "", "text", "extra"]);
    assert_eq!(bench.store.require(&new_id(&result)).unwrap().text, "text");
    ok(&mut bench, "hello_world", &["extra"]);
}

#[test]
fn store_errors_come_back_as_bare_messages() {
    let mut bench = Bench::new();
    assert_eq!(fail(&mut bench, "docmem_delete", &["missing"]), "Node missing not found");
}
