//! R-62 Last reference: "last" names the node most recently placed or content-updated by
//! the router in the current response. Ports browser/js/test_command_router.html.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::*;

const ROOT: &str = "router_test";
const NOTHING_TO_POINT_AT: &str = "no last node in this response: nothing has been placed or updated yet";

fn setup() -> (Bench, Router) {
    let mut bench = Bench::new();
    docmem(&mut bench.store, ROOT);
    let mut router = Router::chat();
    router.begin_response();
    (bench, router)
}

fn create(bench: &mut Bench, router: &mut Router, mode: &str, anchor: &str, text: &str) -> CommandResult {
    let result = bench.run(router, "docmem_create_node", &[mode, anchor, "para", "", "", text]);
    assert!(result.success, "{}", result.result);
    result
}

fn texts_under(bench: &Bench, parent_id: &str) -> Vec<String> {
    texts(&bench.store.children(parent_id).unwrap())
}

fn last_of(result: &CommandResult) -> String {
    result.last_id.clone().expect("the command sets last")
}

#[test]
fn last_before_any_create_in_the_response_fails() {
    let (mut bench, mut router) = setup();
    let result = bench.run(&mut router, "docmem_update_content", &["last", "x"]);
    assert!(!result.success);
    assert_eq!(result.result, NOTHING_TO_POINT_AT);
}

#[test]
fn three_after_inserts_through_last_land_in_order() {
    let (mut bench, mut router) = setup();
    let anchor = create(&mut bench, &mut router, "append-child", ROOT, "anchor");
    create(&mut bench, &mut router, "after", &last_of(&anchor), "A");
    create(&mut bench, &mut router, "after", "last", "B");
    create(&mut bench, &mut router, "after", "last", "C");
    assert_eq!(texts_under(&bench, ROOT), ["anchor", "A", "B", "C"]);
}

#[test]
fn result_text_shows_the_resolved_id_never_the_word_last() {
    let (mut bench, mut router) = setup();
    let first = create(&mut bench, &mut router, "append-child", ROOT, "first");
    let second = create(&mut bench, &mut router, "after", "last", "second");
    assert!(!second.result.replace("as last child", "").split_whitespace().any(|w| w == "last"));
    assert!(second.result.ends_with(&format!("after {}", last_of(&first))));
}

#[test]
fn last_follows_a_move() {
    let (mut bench, mut router) = setup();
    let a = create(&mut bench, &mut router, "append-child", ROOT, "moved");
    let b = create(&mut bench, &mut router, "append-child", ROOT, "target");
    bench.run(&mut router, "docmem_move_node", &["before", &last_of(&a), &last_of(&b)]);
    let updated = bench.run(&mut router, "docmem_update_content", &["last", "moved+updated"]);
    assert!(updated.result.ends_with(&last_of(&a)));
}

#[test]
fn last_follows_a_copy_and_a_summary() {
    let (mut bench, mut router) = setup();
    let a = create(&mut bench, &mut router, "append-child", ROOT, "source");
    let copy = bench.run(&mut router, "docmem_copy_node", &["after", &last_of(&a), &last_of(&a)]);
    assert_eq!(bench.store.require(&last_of(&copy)).unwrap().text, "source");
    let summary = bench.run(&mut router, "docmem_add_summary", &["summary", "", "", "both", &last_of(&a), "last"]);
    assert!(summary.success, "{}", summary.result);
    let after = create(&mut bench, &mut router, "after", "last", "after-summary");
    assert!(after.result.ends_with(&format!("after {}", last_of(&summary))));
}

#[test]
fn begin_response_clears_the_reference() {
    let (mut bench, mut router) = setup();
    create(&mut bench, &mut router, "append-child", ROOT, "stale");
    router.begin_response();
    let result = bench.run(&mut router, "docmem_delete", &["last"]);
    assert!(!result.success);
    assert_eq!(result.result, NOTHING_TO_POINT_AT);
}

#[test]
fn the_next_response_starts_with_nothing_to_point_at() {
    let (mut bench, mut router) = setup();
    bench.respond(&mut router, &fenced(&format!("docmem_create_node(\"append-child\", \"{ROOT}\", \"para\", \"\", \"\", \"x\")")));
    let text = reply_text(bench.respond(&mut router, &fenced("docmem_update_content(\"last\", \"y\")")));
    assert_eq!(text, format!("error docmem_update_content: {NOTHING_TO_POINT_AT}"));
}

#[test]
fn a_failed_command_does_not_move_last() {
    let (mut bench, mut router) = setup();
    let a = create(&mut bench, &mut router, "append-child", ROOT, "kept");
    bench.run(&mut router, "docmem_copy_node", &["after", "nope-not-a-node", &last_of(&a)]);
    let updated = bench.run(&mut router, "docmem_update_content", &["last", "kept"]);
    assert!(updated.result.ends_with(&last_of(&a)));
}

#[test]
fn delete_leaves_last_on_the_placed_node() {
    let (mut bench, mut router) = setup();
    let other = create(&mut bench, &mut router, "append-child", ROOT, "other");
    let placed = create(&mut bench, &mut router, "append-child", ROOT, "placed");
    bench.run(&mut router, "docmem_delete", &[&last_of(&other)]);
    let after = create(&mut bench, &mut router, "after", "last", "after-placed");
    assert!(after.result.ends_with(&format!("after {}", last_of(&placed))));
}

#[test]
fn update_context_and_queries_leave_last_alone() {
    let (mut bench, mut router) = setup();
    let first = create(&mut bench, &mut router, "append-child", ROOT, "first");
    let second = create(&mut bench, &mut router, "append-child", ROOT, "second");
    for (name, args) in [
        ("docmem_update_context", vec![last_of(&first), "para".into(), "".into(), "".into()]),
        ("docmem_structure", vec![ROOT.into()]),
        ("docmem_search", vec![ROOT.into(), "first".into()]),
        ("docmem_create", vec!["elsewhere".into()]),
    ] {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let result = bench.run(&mut router, name, &args);
        assert!(result.success, "{name}: {}", result.result);
        assert_eq!(result.last_id, None, "{name}");
    }
    let after = create(&mut bench, &mut router, "after", "last", "after-second");
    assert!(after.result.ends_with(&format!("after {}", last_of(&second))));
}

#[test]
fn update_content_moves_last_to_the_updated_node() {
    let (mut bench, mut router) = setup();
    let first = create(&mut bench, &mut router, "append-child", ROOT, "first");
    create(&mut bench, &mut router, "append-child", ROOT, "second");
    bench.run(&mut router, "docmem_update_content", &[&last_of(&first), "first edited"]);
    let after = create(&mut bench, &mut router, "after", "last", "after-first");
    assert!(after.result.ends_with(&format!("after {}", last_of(&first))));
}

#[test]
fn docmem_create_refuses_last_as_a_root_name() {
    let (mut bench, mut router) = setup();
    let result = bench.run(&mut router, "docmem_create", &["last"]);
    assert!(!result.success);
    assert!(result.result.contains("reserved node reference"), "{}", result.result);
}
