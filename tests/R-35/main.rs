//! R-35 Search: three modes through one regex engine, ordered hits with paths and snippets.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::*;

use faihelpers::search::{SEARCH_LIMIT, SNIPPET_RADIUS};

const TREE: &str = "
Alpha Fox here
  deep FOX
    deeper fox
quiet :: note:topic:the fox
B
";

fn hit_texts(result: &SearchResult) -> Vec<String> {
    result.hits.iter().map(|h| h.node.text.clone()).collect()
}

#[test]
fn literal_matches_text_and_context_case_insensitively_by_depth_then_order() {
    let mut store = memory_store();
    let tree = build_tree(&mut store, "doc", TREE);
    let result = store.search("doc", SearchMode::Literal, "fOx").unwrap();
    assert_eq!(hit_texts(&result), ["Alpha Fox here", "quiet", "deep FOX", "deeper fox"]);
    assert!(!result.truncated);
    let quiet = &result.hits[1];
    assert_eq!(quiet.snippet, None);
    assert_eq!(result.hits[0].snippet.as_deref(), Some("Alpha Fox here"));
    let deeper = &result.hits[3];
    assert_eq!(deeper.path, ["doc".to_string(), tree.id("Alpha Fox here"), tree.id("deep FOX"), tree.id("deeper fox")]);
}

#[test]
fn literal_treats_regex_characters_as_plain() {
    let mut store = memory_store();
    build_tree(&mut store, "doc", "cost (a+b)*2\nab\n");
    assert_eq!(hit_texts(&store.search("doc", SearchMode::Literal, "(a+b)*").unwrap()), ["cost (a+b)*2"]);
}

#[test]
fn wildcard_star_and_question_mark_span_any_characters_including_newlines() {
    let mut store = memory_store();
    build_tree(&mut store, "doc", "f then x\nfx\nno match\n");
    store.create_node(Placement::AppendChild, "doc", "f\nx", &note_context()).unwrap();
    let star = store.search("doc", SearchMode::Wildcard, "F*X").unwrap();
    assert_eq!(hit_texts(&star), ["f then x", "fx", "f\nx"]);
    let one = store.search("doc", SearchMode::Wildcard, "f?x").unwrap();
    assert_eq!(hit_texts(&one), ["f\nx"]);
    let literal_rest = store.search("doc", SearchMode::Wildcard, "f.x").unwrap();
    assert!(literal_rest.hits.is_empty());
}

#[test]
fn regex_mode_uses_the_pattern_as_written() {
    let mut store = memory_store();
    build_tree(&mut store, "doc", "order 66\norder sixty\n");
    let result = store.search("doc", SearchMode::Regex, "ORDER \\d+").unwrap();
    assert_eq!(hit_texts(&result), ["order 66"]);
}

#[test]
fn searching_from_an_interior_node_gives_paths_from_the_root() {
    let mut store = memory_store();
    let tree = build_tree(&mut store, "doc", TREE);
    let result = store.search(&tree.id("deep FOX"), SearchMode::Literal, "fox").unwrap();
    assert_eq!(hit_texts(&result), ["deep FOX", "deeper fox"]);
    assert_eq!(result.hits[0].path, ["doc".to_string(), tree.id("Alpha Fox here"), tree.id("deep FOX")]);
}

#[test]
fn more_than_the_limit_is_truncated_and_flagged() {
    let mut store = memory_store();
    docmem(&mut store, "doc");
    for i in 0..=SEARCH_LIMIT {
        append(&mut store, "doc", &format!("hit {i}"));
    }
    let result = store.search("doc", SearchMode::Literal, "hit").unwrap();
    assert_eq!(result.hits.len(), SEARCH_LIMIT);
    assert!(result.truncated);
    assert_eq!(result.hits[0].node.text, "hit 0");
}

#[test]
fn an_invalid_regex_and_an_empty_pattern_are_errors() {
    let mut store = memory_store();
    build_tree(&mut store, "doc", TREE);
    assert!(matches!(store.search("doc", SearchMode::Regex, "(unclosed"), Err(StoreError::InvalidPattern { .. })));
    for mode in [SearchMode::Literal, SearchMode::Wildcard, SearchMode::Regex] {
        let err = store.search("doc", mode, "").unwrap_err();
        assert!(matches!(err, StoreError::EmptyPattern));
        assert_eq!(err.to_string(), "pattern must be a non-empty string");
    }
    assert!(matches!(store.search("ghost", SearchMode::Literal, "x"), Err(StoreError::NotFound { .. })));
}

#[test]
fn the_snippet_is_a_window_around_the_first_match() {
    let mut store = memory_store();
    docmem(&mut store, "doc");
    let pad = |c: &str, n: usize| c.repeat(n);
    let text = format!("{}  needle\n\n{}", pad("x", 100), pad("y", 100));
    append(&mut store, "doc", &text);
    let result = store.search("doc", SearchMode::Literal, "NEEDLE").unwrap();
    // The window holds SNIPPET_RADIUS characters each side; whitespace runs collapse.
    let expected = format!("…{} needle {}…", pad("x", SNIPPET_RADIUS - 2), pad("y", SNIPPET_RADIUS - 2));
    assert_eq!(result.hits[0].snippet.as_deref(), Some(expected.as_str()));
}

#[test]
fn a_long_snippet_body_is_elided_in_the_middle() {
    let mut store = memory_store();
    docmem(&mut store, "doc");
    let text = format!("{}{}", "a".repeat(300), "b".repeat(10));
    append(&mut store, "doc", &text);
    let result = store.search("doc", SearchMode::Regex, "a+").unwrap();
    let half = 2 * SNIPPET_RADIUS;
    let expected = format!("{} […] {}{}", "a".repeat(half), "a".repeat(half - 10), "b".repeat(10));
    assert_eq!(result.hits[0].snippet.as_deref(), Some(expected.as_str()));
}
