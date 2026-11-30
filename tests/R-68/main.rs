//! R-68 Context message: optional focus and partial markers, a blank line after them, then
//! one block per node with its metadata line indented by depth below the start.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::chat::context_message;
use faihelpers::node::metadata_line;

const TREE: &str = "
A
  A1
    A1x
B
";

fn block(store: &faihelpers::Store, id: &str, depth: usize) -> String {
    let node = store.require(id).unwrap();
    format!("{}{}\n{}", "  ".repeat(depth), metadata_line(&node), node.text)
}

#[test]
fn an_unfocused_whole_docmem_has_no_marker() {
    let mut store = memory_store();
    let t = build_tree(&mut store, "doc", TREE);
    let expansion = store.expand_to_length("doc", 1000).unwrap();
    let expected = [
        block(&store, "doc", 0),
        block(&store, &t.id("A"), 1),
        block(&store, &t.id("A1"), 2),
        block(&store, &t.id("A1x"), 3),
        block(&store, &t.id("B"), 1),
    ]
    .join("\n\n");
    assert_eq!(context_message("doc", None, &expansion), expected);
}

#[test]
fn a_focused_docmem_leads_with_the_focus_marker_and_indents_from_the_focus_node() {
    let mut store = memory_store();
    let t = build_tree(&mut store, "doc", TREE);
    let a = t.id("A");
    let expansion = store.expand_to_length(&a, 1000).unwrap();
    let marker = format!(
        "[focus: showing only the subtree of {a} within docmem doc; call docmem_focus(\"doc\", \"doc\") to restore the full tree]"
    );
    let body = [block(&store, &a, 0), block(&store, &t.id("A1"), 1), block(&store, &t.id("A1x"), 2)].join("\n\n");
    assert_eq!(context_message("doc", Some(&a), &expansion), format!("{marker}\n\n{body}"));
}

#[test]
fn a_cut_expansion_leads_with_the_partial_marker() {
    let mut store = memory_store();
    let t = build_tree(&mut store, "doc", TREE);
    // The root costs nothing; B and A cost one token each; A1 does not fit.
    let expansion = store.expand_to_length("doc", 2).unwrap();
    let marker = "[partial: 3 of 5 nodes shown (token budget); call docmem_structure(\"doc\") to see the omitted subtrees]";
    let body = [block(&store, "doc", 0), block(&store, &t.id("A"), 1), block(&store, &t.id("B"), 1)].join("\n\n");
    assert_eq!(context_message("doc", None, &expansion), format!("{marker}\n\n{body}"));
}

#[test]
fn focus_and_partial_markers_appear_in_that_order() {
    let mut store = memory_store();
    let t = build_tree(&mut store, "doc", TREE);
    let a = t.id("A");
    let expansion = store.expand_to_length(&a, 1).unwrap();
    let text = context_message("doc", Some(&a), &expansion);
    let lines: Vec<&str> = text.lines().collect();
    assert!(lines[0].starts_with(&format!("[focus: showing only the subtree of {a} ")));
    assert_eq!(
        lines[1],
        format!("[partial: 1 of 3 nodes shown (token budget); call docmem_structure(\"{a}\") to see the omitted subtrees]")
    );
    assert_eq!(lines[2], "");
    assert_eq!(&text[text.find("\n\n").unwrap() + 2..], block(&store, &a, 0));
}
