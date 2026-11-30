//! R-73 State block parse and rewrite: lenient parse with unknown keys kept in order, a
//! missing block reading as queued, a pair without "=" malformed; rewrite changes only the
//! block and never the instruction.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use faihelpers::task_state::{instruction_text, parse_task_state, write_state_block, TaskState, RETRY_LIMIT};
use faihelpers::StateBlock;

fn pairs(state: &StateBlock) -> Vec<(String, String)> {
    state.pairs().to_vec()
}

fn kv(items: &[(&str, &str)]) -> Vec<(String, String)> {
    items.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

#[test]
fn a_missing_block_reads_as_queued() {
    let TaskState { state, malformed } = parse_task_state("Do the thing");
    assert_eq!((pairs(&state), malformed), (kv(&[("status", "queued")]), false));
}

#[test]
fn unknown_keys_are_preserved_in_order() {
    let TaskState { state, malformed } = parse_task_state("{status=queued, owner=rob, read=a b}\nText");
    assert_eq!((pairs(&state), malformed), (kv(&[("status", "queued"), ("owner", "rob"), ("read", "a b")]), false));
}

#[test]
fn a_pair_without_equals_is_malformed_and_empty() {
    let TaskState { state, malformed } = parse_task_state("{status=queued, nonsense}\nText");
    assert_eq!((pairs(&state), malformed), (vec![], true));
}

#[tokio::test]
async fn a_malformed_block_is_warned_about_when_the_task_is_selected() {
    let mut store = common::memory_store();
    let tree = common::build_tasks(&mut store, "work", "{status=queued, nonsense} A");
    let a = tree.id("A");
    let rig = common::rig(store, vec![common::reply(&common::fenced("finish(\"a\")"), 1, 1)]);
    rig.run("work", None).await;
    let warning = format!("warning: malformed state block on {a}; treating as empty");
    assert!(rig.log().contains(&warning), "{:?}", rig.log());
}

#[test]
fn empty_pairs_are_ignored() {
    assert_eq!(pairs(&parse_task_state("{status=queued,,}").state), kv(&[("status", "queued")]));
}

#[test]
fn keys_and_values_are_trimmed_after_leading_whitespace() {
    let state = parse_task_state("  {  status = waiting ,  chat = chat_1  }").state;
    assert_eq!(pairs(&state), kv(&[("status", "waiting"), ("chat", "chat_1")]));
}

#[test]
fn a_value_splits_on_its_first_equals() {
    assert_eq!(pairs(&parse_task_state("{note=a=b}").state), kv(&[("note", "a=b")]));
}

#[test]
fn format_joins_pairs_with_comma_space() {
    assert_eq!(StateBlock::from_pairs(&[("status", "queued"), ("attempts", "2")]).format(), "{status=queued, attempts=2}");
}

#[test]
fn format_and_parse_round_trip() {
    let state = StateBlock::from_pairs(&[("status", "done"), ("chat", "c1")]);
    assert_eq!(parse_task_state(&state.format()).state, state);
}

#[test]
fn rewrite_prepends_a_block_when_the_text_has_none() {
    let state = StateBlock::from_pairs(&[("status", "queued")]);
    assert_eq!(write_state_block("Write the scene", &state), "{status=queued}\nWrite the scene");
}

#[test]
fn rewrite_replaces_in_place_and_leaves_the_instruction_untouched() {
    let state = StateBlock::from_pairs(&[("status", "running"), ("attempts", "1")]);
    assert_eq!(
        write_state_block("{status=queued}\nWrite the scene\n\nWith {braces} inside", &state),
        "{status=running, attempts=1}\nWrite the scene\n\nWith {braces} inside"
    );
}

#[test]
fn set_keeps_a_key_in_its_place_and_appends_a_new_one() {
    let mut state = parse_task_state("{owner=rob, status=queued}").state;
    state.set("status", "running");
    state.set("attempts", "1");
    assert_eq!(state.format(), "{owner=rob, status=running, attempts=1}");
}

#[test]
fn instruction_text_strips_the_block_and_one_newline() {
    assert_eq!(instruction_text("{status=queued}\n\nTwo newlines before"), "\nTwo newlines before");
    assert_eq!(instruction_text("Plain instruction"), "Plain instruction");
}

#[test]
fn the_read_list_splits_on_whitespace_and_is_empty_when_absent() {
    assert_eq!(StateBlock::new().read_list(), Vec::<String>::new());
    assert_eq!(StateBlock::from_pairs(&[("read", " a  b ")]).read_list(), vec!["a", "b"]);
}

#[test]
fn retry_limit_is_the_tasks_own_or_retry_limit() {
    assert_eq!(StateBlock::new().retry_limit(), Ok(RETRY_LIMIT));
    assert_eq!(RETRY_LIMIT, 3);
    assert_eq!(StateBlock::from_pairs(&[("retry_limit", "5")]).retry_limit(), Ok(5));
}
