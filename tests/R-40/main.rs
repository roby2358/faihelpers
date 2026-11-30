//! R-40 Text import: one readonly node per trimmed, non-empty piece, under a writable root.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::*;

fn assert_imported(store: &Store, root_id: &str, context_type: &str, expected: &[&str]) {
    let root = store.require(root_id).unwrap();
    assert!(!root.readonly);
    assert_eq!(root.context(), Context::new("root", "purpose", "document"));
    let children = store.children(root_id).unwrap();
    assert_eq!(texts(&children), expected);
    for child in &children {
        assert!(child.readonly, "{} is writable", child.id);
        assert_eq!(child.context(), Context::new(context_type, "source", "upload"));
    }
}

#[test]
fn lines_become_trimmed_readonly_nodes_in_order() {
    let mut store = memory_store();
    let root_id = store.import_text("notes.txt", "  first line  \n\n\nsecond\r\n   \nthird", TextMode::Lines).unwrap();
    // The root id is the name without its extension and the clock's first reading.
    let first_reading = faihelpers::clock::iso_from_millis(CLOCK_START_MS).replace([':', '.'], "-");
    assert_eq!(root_id, format!("notes.{first_reading}"));
    assert_imported(&store, &root_id, "line", &["first line", "second", "third"]);
}

#[test]
fn paragraphs_split_on_blank_lines_and_are_trimmed() {
    let mut store = memory_store();
    let text = "para one\nstill one  \n\n  \n para two \r\n\r\npara three\n\n";
    let root_id = store.import_text("story.md", text, TextMode::Paragraphs).unwrap();
    assert_imported(&store, &root_id, "paragraph", &["para one\nstill one", "para two", "para three"]);
}

#[test]
fn a_file_with_no_pieces_is_an_error_and_creates_nothing() {
    let (mut store, raw, _) = file_store("r40_empty");
    for mode in [TextMode::Lines, TextMode::Paragraphs] {
        let err = store.import_text("empty.txt", " \n\r\n\t\n", mode).unwrap_err();
        assert!(matches!(err, StoreError::NothingToImport), "{err:?}");
    }
    assert_eq!(node_count(&raw), 0);
}
