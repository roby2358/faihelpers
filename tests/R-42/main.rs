//! R-42 Reseed: a seed docmem's tree is replaced with its shipped content; other ids are refused.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::*;

#[test]
fn reseed_restores_the_shipped_root_prompt() {
    let mut store = memory_store();
    store.seed().unwrap();
    let prompt = store.require("fairoot").unwrap();
    store.update_content(&prompt, "edited").unwrap();
    append(&mut store, "root-prompt", "an extra node");
    store.reseed("root-prompt").unwrap();
    assert_eq!(child_ids(&store, "root-prompt"), ["fairoot"]);
    assert_eq!(store.require("fairoot").unwrap().text, SHIPPED_ROOT_PROMPT);
}

#[test]
fn reseed_refuses_an_id_that_is_not_a_seed() {
    let (mut store, raw, _) = file_store("r42_not_seed");
    store.seed().unwrap();
    docmem(&mut store, "tasks");
    let before = snapshot(&raw);
    let err = store.reseed("tasks").unwrap_err();
    assert!(matches!(err, StoreError::NotASeed { .. }), "{err:?}");
    assert_eq!(snapshot(&raw), before);
}
