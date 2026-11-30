//! R-10 Atomic operations: a multi-row operation forced to fail partway leaves the store as it was.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::*;

// Each test makes the database refuse one row change that comes after others in the same
// operation, so the failure lands midway, then compares every row of the table.

#[test]
fn a_failed_delete_subtree_deletes_nothing() {
    let (mut store, raw, _) = file_store("r10_delete");
    let tree = build_tree(&mut store, "doc", "boom\n  one\n    two\n  three\n");
    let before = snapshot(&raw);
    // Descendants go first, so the refused row is the last one deleted.
    refuse(&raw, "DELETE", "OLD.text = 'boom'");
    let err = store.delete_subtree(&tree.id("boom")).unwrap_err();
    assert!(matches!(err, StoreError::Database(_)), "{err:?}");
    assert_eq!(snapshot(&raw), before);
}

#[test]
fn a_failed_move_leaves_no_renumbering() {
    let (mut store, raw, _) = file_store("r10_move");
    let tree = build_tree(&mut store, "doc", "anchor\nend\nsection\n  boom\n");
    squeeze_gap(&raw, &tree.id("anchor"), &tree.id("end"));
    let before = snapshot(&raw);
    // The move renumbers doc's children first, then the refused parent change fails.
    refuse(&raw, "UPDATE", "OLD.text = 'boom' AND NEW.parent_id IS NOT OLD.parent_id");
    let err = store.move_node(Placement::After, &tree.id("boom"), &tree.id("anchor")).unwrap_err();
    assert!(matches!(err, StoreError::Database(_)), "{err:?}");
    assert_eq!(snapshot(&raw), before);
}

#[test]
fn a_failed_copy_inserts_nothing_and_leaves_no_renumbering() {
    let (mut store, raw, _) = file_store("r10_copy");
    let tree = build_tree(&mut store, "doc", "anchor\nend\nsource\n  kept\n  boom\n");
    squeeze_gap(&raw, &tree.id("anchor"), &tree.id("end"));
    let before = snapshot(&raw);
    // Renumbering, the copy's top node and its first child are written before the refusal.
    refuse(&raw, "INSERT", "NEW.text = 'boom'");
    let err = store.copy_node(Placement::After, &tree.id("source"), &tree.id("anchor")).unwrap_err();
    assert!(matches!(err, StoreError::Database(_)), "{err:?}");
    assert_eq!(snapshot(&raw), before);
}

#[test]
fn a_failed_toml_import_neither_deletes_the_old_docmem_nor_inserts_any_node() {
    let (mut store, raw, _) = file_store("r10_import");
    build_tree(&mut store, "doc", "old\n  older\n");
    let before = snapshot(&raw);
    // The old docmem is deleted and the root and first node inserted before the refusal.
    refuse(&raw, "INSERT", "NEW.text = 'boom'");
    let text = "[doc]\nparent-node-id=\ncontext=\"root:purpose:document\"\ncontent=\"\"\n\n\
                [a]\nparent-node-id=doc\ncontext=\"note::\"\ncontent=\"fine\"\n\n\
                [b]\nparent-node-id=doc\ncontext=\"note::\"\ncontent=\"boom\"";
    let err = store.import_toml(text).unwrap_err();
    assert!(matches!(err, StoreError::Database(_)), "{err:?}");
    assert_eq!(snapshot(&raw), before);
}

#[test]
fn a_failed_reseed_leaves_the_edited_seed_in_place() {
    let (mut store, raw, _) = file_store("r10_reseed");
    store.seed().unwrap();
    let prompt = store.require("fairoot").unwrap();
    store.update_content(&prompt, "edited").unwrap();
    let before = snapshot(&raw);
    // The seed is deleted and its root reinserted before the prompt node is refused.
    refuse(&raw, "INSERT", "NEW.id = 'fairoot'");
    let err = store.reseed("root-prompt").unwrap_err();
    assert!(matches!(err, StoreError::Database(_)), "{err:?}");
    assert_eq!(snapshot(&raw), before);
}

#[test]
fn a_failed_add_summary_leaves_no_summary_and_moves_nothing() {
    let (mut store, raw, _) = file_store("r10_summary");
    let tree = build_tree(&mut store, "doc", "first\n  child\nsecond\nboom\n");
    let before = snapshot(&raw);
    // The summary is inserted and the first two nodes reparented before the refusal.
    refuse(&raw, "UPDATE", "OLD.text = 'boom' AND NEW.parent_id IS NOT OLD.parent_id");
    let err = store
        .add_summary(&tree.id("first"), &tree.id("boom"), "s", &Context::new("summary", "", ""))
        .unwrap_err();
    assert!(matches!(err, StoreError::Database(_)), "{err:?}");
    assert_eq!(snapshot(&raw), before);
}
