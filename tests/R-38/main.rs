//! R-38 TOML export: importing an export gives back every field but the timestamps.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::*;

/// Every field a round trip must keep: all but the timestamps, which import sets to now.
fn kept(store: &Store, root: &str) -> Vec<Node> {
    store
        .nodes(root)
        .unwrap()
        .into_iter()
        .map(|n| Node { created_at: String::new(), updated_at: String::new(), ..n })
        .collect()
}

fn round_trip(store: &Store, root: &str) -> Store {
    let text = store.export_toml(root).unwrap();
    let mut fresh = memory_store();
    assert_eq!(fresh.import_toml(&text).unwrap(), root);
    fresh
}

#[test]
fn awkward_contents_survive_a_round_trip_exactly() {
    let (mut store, raw, _) = file_store("r38_awkward");
    let tree = build_tree(&mut store, "doc", "parent :: task:lens:2026-09-13T23:35:40.026Z\n  child\nsibling\n");
    let contents = [
        "she said \"hi\"",
        "back\\slash and \\\" mixed",
        "triple \"\"\" inside\n\"\"\"\nand \\\"\"\" escaped-looking",
        "\n\nblank lines\n\n\nbetween\n\n",
        "   leading and trailing spaces   ",
        "\n  indented first line\n\ttab\n",
        "# not a comment\n[not-a-section]\n\nparent-node-id=nope",
        "",
    ];
    for text in contents {
        append(&mut store, &tree.id("child"), text);
    }
    raw.execute("UPDATE nodes SET readonly = 1 WHERE text = 'sibling'", []).unwrap();
    let fresh = round_trip(&store, "doc");
    assert_eq!(kept(&fresh, "doc"), kept(&store, "doc"));
}

#[test]
fn every_short_string_over_the_awkward_characters_survives_a_round_trip() {
    let alphabet = ['"', '\\', '\n', '\r', '\t', ' ', 'a', '#', '['];
    let mut strings = vec![String::new()];
    let mut frontier = vec![String::new()];
    for _ in 0..3 {
        frontier = frontier.iter().flat_map(|s| alphabet.iter().map(move |c| format!("{s}{c}"))).collect();
        strings.extend(frontier.iter().cloned());
    }
    let mut store = memory_store();
    docmem(&mut store, "doc");
    for text in &strings {
        append(&mut store, "doc", text);
    }
    let fresh = round_trip(&store, "doc");
    assert_eq!(kept(&fresh, "doc"), kept(&store, "doc"));
}
