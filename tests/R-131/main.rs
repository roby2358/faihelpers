//! R-131 Ledger restore: when a worker has removed its state block, the counters and chat
//! held at run start are put back with a log line, the outcome applies, and the harness
//! keeps going.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::model::{ModelError, REQUEST};

#[tokio::test]
async fn a_worker_that_replaces_its_text_and_suspends_gets_its_ledger_back() {
    let mut store = memory_store();
    let tree = build_tasks(&mut store, "work", "{status=queued, attempts=4, failures=1, tokens_in=7, tokens_out=8} A\n{status=queued} B");
    let a = tree.id("A");
    let rig = rig(store, vec![
        reply(&fenced(&format!("docmem_update_content(\"{a}\", \"just prose now\")\nsuspend()")), 1, 2),
        reply(&fenced("finish(\"b\")"), 1, 1),
        reply(&fenced("finish(\"a\")"), 1, 1),
    ]);
    let handle = rig.supervisor.start("work", "test/model", None).unwrap();
    handle.await.unwrap();
    let log = rig.log();
    assert!(log.contains(&format!("restored attempts, failures, chat, tokens_in, tokens_out on {a} from the start of its run")), "{log:?}");
    assert!(log.contains(&format!("suspend {a}; queued (failures 0, tokens 8 in 10 out)")), "{log:?}");
    let restored_line = log.iter().position(|l| l.starts_with("restored")).unwrap();
    assert!(log[restored_line + 1..].iter().any(|l| l.starts_with("running ")), "the harness kept going");
}

#[tokio::test]
async fn the_restored_block_holds_the_values_from_run_start_above_the_new_text() {
    let mut store = memory_store();
    let tree = build_tasks(&mut store, "work", "{status=queued, attempts=4, failures=2, tokens_in=7, tokens_out=8} A");
    let a = tree.id("A");
    let rig = rig(store, vec![
        reply(&fenced(&format!("docmem_update_content(\"{a}\", \"just prose now\")")), 1, 2),
        Step::Fail(ModelError::api("400", REQUEST)),
    ]);
    rig.run("work", None).await;
    let text = rig.node(&a).text;
    assert!(text.ends_with("}\njust prose now"), "{text}");
    let state = rig.state(&a);
    let expected = faihelpers::StateBlock::from_pairs(&[("status", "failed"), ("attempts", "5"), ("failures", "3"), ("tokens_in", "8"), ("tokens_out", "10")]);
    assert_eq!(ledger(&state), ledger(&expected));
    assert!(state.get("chat").unwrap().starts_with("chat_"));
}
