//! R-46 No automatic summaries: the agent loop never creates a summary node.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::*;
use tokio_util::sync::CancellationToken;

#[tokio::test]
async fn a_run_of_many_tool_rounds_leaves_only_message_nodes() {
    let memory = memory_with_chat("chat_t");
    let mut steps: Vec<Step> = (0..6).map(|i| reply(&fenced(&format!("docmem_create(\"d{i}\")")), 1, 1)).collect();
    steps.push(reply(&fenced("hello_world()"), 1, 1));
    steps.push(reply("All done, no tools.", 1, 1));
    let client = ScriptedClient::new(steps);
    let result =
        run_agent(&memory, &client, &mut Router::chat(), "chat_t", plain_options(20, CancellationToken::new()), "go")
            .await
            .unwrap();
    assert_eq!(result.reason, Reason::NoCommands);
    let children = transcript(&memory, "chat_t");
    assert_eq!(children.len(), 1 + 8 + 7);
    assert!(children.iter().all(|(context_type, _, _)| context_type == "message"));
}
