//! R-64 Context field form: agent commands trim each context field and refuse one longer
//! than CONTEXT_FIELD_MAX, an empty context_type, and an empty docmem_create root id; other
//! writers are not limited.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::commands::CONTEXT_FIELD_MAX;
use faihelpers::*;

const LONG: &str = "abcdefghijklmnopqrstuvwxy";

fn run(bench: &mut Bench, name: &str, args: &[&str]) -> CommandResult {
    bench.run(&mut Router::chat(), name, args)
}

#[test]
fn the_long_value_is_one_past_the_limit() {
    assert_eq!(LONG.chars().count(), CONTEXT_FIELD_MAX + 1);
}

#[test]
fn a_field_longer_than_the_limit_is_refused_with_its_length() {
    let mut bench = Bench::new();
    docmem(&mut bench.store, "doc");
    let node = append(&mut bench.store, "doc", "text");
    let cases: &[(&str, Vec<&str>, &str)] = &[
        ("docmem_create_node", vec!["append-child", "doc", LONG, "", ""], "docmem_create_node requires context_type"),
        ("docmem_create_node", vec!["append-child", "doc", "t", LONG, ""], "docmem_create_node requires context_name"),
        ("docmem_update_context", vec![&node.id, "t", "", LONG], "docmem_update_context requires context_value"),
        ("docmem_add_summary", vec![LONG, "", "", "s", &node.id, &node.id], "docmem_add_summary requires context_type"),
        ("docmem_create", vec![LONG], "docmem_create requires root-id"),
    ];
    for (name, args, lead) in cases {
        let result = run(&mut bench, name, args);
        assert!(!result.success);
        assert_eq!(result.result, format!("{lead} to be a string of length 0 to 24, got length 25"));
    }
    assert_eq!(child_ids(&bench.store, "doc"), [node.id.as_str()]);
    assert_eq!(bench.store.require(&node.id).unwrap().context(), note_context());
}

#[test]
fn an_empty_context_type_is_refused() {
    let mut bench = Bench::new();
    docmem(&mut bench.store, "doc");
    let result = run(&mut bench, "docmem_create_node", &["append-child", "doc", "   ", "n", "v"]);
    assert!(!result.success);
    assert_eq!(result.result, "docmem_create_node requires context_type to be a string of length 0 to 24");
}

#[test]
fn an_empty_root_id_is_refused() {
    let mut bench = Bench::new();
    for id in ["", "  "] {
        let result = run(&mut bench, "docmem_create", &[id]);
        assert!(!result.success);
        assert_eq!(result.result, "docmem_create requires root-id to be a string of length 0 to 24");
    }
    assert!(bench.store.roots().unwrap().is_empty());
}

#[test]
fn empty_name_and_value_are_accepted() {
    let mut bench = Bench::new();
    docmem(&mut bench.store, "doc");
    let result = run(&mut bench, "docmem_create_node", &["append-child", "doc", "t", "", ""]);
    assert!(result.success, "{}", result.result);
    let node = bench.store.require(&result.last_id.unwrap()).unwrap();
    assert_eq!(node.context(), Context::new("t", "", ""));
}

#[test]
fn padded_fields_and_root_ids_are_trimmed() {
    let mut bench = Bench::new();
    let created = run(&mut bench, "docmem_create", &["  doc \n"]);
    assert_eq!(created.result, "docmem_create: created docmem doc");
    assert_eq!(created.created_root.as_deref(), Some("doc"));
    let padded = format!("  {}  ", &LONG[..CONTEXT_FIELD_MAX]);
    let result = run(&mut bench, "docmem_create_node", &["append-child", "doc", " t ", "\tname", &padded]);
    assert!(result.success, "{}", result.result);
    let node = bench.store.require(&result.last_id.unwrap()).unwrap();
    assert_eq!(node.context(), Context::new("t", "name", &LONG[..CONTEXT_FIELD_MAX]));
}

#[test]
fn the_store_accepts_what_the_commands_refuse() {
    let mut store = memory_store();
    docmem(&mut store, "doc");
    let node = store.create_node(Placement::AppendChild, "doc", "text", &Context::new(LONG, LONG, LONG)).unwrap();
    assert_eq!(node.context_type, LONG);
}
