//! R-76 Read-set: the task root, then the read keys from the task up to the root without
//! duplicates; a docmem a worker creates joins the running read-set and the task root's
//! read key, under the id the command created; a later sibling task sees it.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::harness::read_set_for;
use faihelpers::task_state::parse_block;

#[test]
fn ids_run_from_the_root_through_each_read_key_up_to_the_root_without_duplicates() {
    let mut store = memory_store();
    let tree = build_tasks(&mut store, "work", "{status=waiting, read=p1 shared} P\n  {status=queued, read=t1 shared} T");
    let root = store.require("work").unwrap();
    store.update_content(&root, "{read=r1 t1}").unwrap();
    let task = store.require(&tree.id("T")).unwrap();
    assert_eq!(read_set_for(&store, "work", &task).unwrap(), vec!["work", "t1", "shared", "p1", "r1"]);
}

/// A model message whose text starts with the metadata line of the root.
fn shows(texts: &[String], root: &str) -> bool {
    texts.iter().any(|t| t.starts_with(&format!("{root} root:purpose:document ")))
}

#[tokio::test]
async fn a_created_docmem_joins_the_next_model_call_the_root_key_and_a_later_sibling() {
    let mut store = memory_store();
    let tree = build_tasks(&mut store, "work", "{status=queued} A\n{status=queued} B");
    let rig = rig(store, vec![
        reply(&fenced("docmem_create(\"  notes  \")\ndocmem_create_node(\"append-child\", \"notes\", \"note\", \"\", \"\", \"first\")"), 1, 1),
        reply(&fenced("finish(\"a\")"), 1, 1),
        reply(&fenced("finish(\"b\")"), 1, 1),
    ]);
    rig.run("work", None).await;
    assert!(!shows(&rig.request_texts(0), "notes"));
    assert!(shows(&rig.request_texts(1), "notes"), "the next call of the same run");
    assert!(shows(&rig.request_texts(2), "notes"), "the later sibling");
    let root = rig.node("work");
    let faihelpers::task_state::BlockParse::Pairs(block) = parse_block(&root.text) else { panic!("{}", root.text) };
    let keys: Vec<&str> = block.pairs().iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!((block.get("read"), keys), (Some("notes"), vec!["read", "updated"]));
    assert!(rig.state(&tree.id("B")).get("read").is_none());
}

#[tokio::test]
async fn a_created_docmem_already_in_the_read_set_is_not_added_again() {
    let mut store = memory_store();
    build_tasks(&mut store, "work", "{status=queued, read=notes} A");
    let root = store.require("work").unwrap();
    store.update_content(&root, "{read=notes}\nThe queue").unwrap();
    let rig = rig(store, vec![reply(&fenced("docmem_create(\"notes\")"), 1, 1), reply(&fenced("finish(\"a\")"), 1, 1)]);
    rig.run("work", None).await;
    assert_eq!(rig.node("work").text, "{read=notes}\nThe queue");
}

#[tokio::test]
async fn a_root_with_other_keys_keeps_them_and_its_text() {
    let mut store = memory_store();
    build_tasks(&mut store, "work", "{status=queued} A");
    let root = store.require("work").unwrap();
    store.update_content(&root, "{owner=rob, read=old}\nThe queue").unwrap();
    let rig = rig(store, vec![reply(&fenced("docmem_create(\"fresh\")"), 1, 1), reply(&fenced("finish(\"a\")"), 1, 1)]);
    rig.run("work", None).await;
    let text = rig.node("work").text;
    assert!(text.starts_with("{owner=rob, read=old fresh, updated="), "{text}");
    assert!(text.ends_with("}\nThe queue"), "{text}");
}
