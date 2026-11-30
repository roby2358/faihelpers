//! R-51 No side tables: everything the harness needs is in node text and context, so a
//! task docmem exported, imported into an empty store and started continues from the tree.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;

#[tokio::test]
async fn a_queue_carried_through_toml_continues_with_the_same_counters_and_chat() {
    let mut store = memory_store();
    faihelpers::chat::create_chat_session(&mut store, "chat_kept").unwrap();
    build_tasks(&mut store, "work", "{status=done} A\n{status=queued, attempts=2, failures=1, chat=chat_kept, tokens_in=5, tokens_out=6} B");
    let dump = store.export_all_toml().unwrap();
    let mut fresh = memory_store();
    fresh.import_dump(&dump).unwrap();
    let b = fresh.children("work").unwrap()[1].id.clone();
    let rig = rig(fresh, vec![reply(&fenced("finish(\"b\")"), 1, 1)]);
    rig.run("work", None).await;
    let state = rig.state(&b);
    assert_eq!(
        (state.get("attempts"), state.get("failures"), state.get("chat"), state.get("tokens_in"), state.get("tokens_out")),
        (Some("3"), Some("0"), Some("chat_kept"), Some("6"), Some("7"))
    );
}
