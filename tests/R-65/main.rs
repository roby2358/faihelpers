//! R-65 Tool prompts: three fixed texts, sent together, that between them name every command.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::*;
use faihelpers::chat::{create_chat_session, message_list, ChatView};
use faihelpers::commands::known_commands;
use faihelpers::prompts::{tool_prompts, DOCMEM_PROMPT, PYTOOL_PROMPT, SYSTEM_PROMPT};
use faihelpers::FocusRegistry;

#[test]
fn the_message_list_sends_the_prompts_once_as_one_message() {
    let mut store = memory_store();
    store.seed().unwrap();
    create_chat_session(&mut store, "talk").unwrap();
    let view = ChatView { chat_id: "talk".to_string(), read_set: None, lens: None };
    let list = message_list(&store, &mut FocusRegistry::new(), &view).unwrap();
    let carrying: Vec<&serde_json::Value> =
        list.iter().filter(|m| m["content"].as_str().is_some_and(|c| c.contains(PYTOOL_PROMPT))).collect();
    assert_eq!(carrying.len(), 1);
    assert_eq!(carrying[0]["content"], tool_prompts());
    assert_eq!(carrying[0]["role"], "system");
}

#[test]
fn the_three_prompts_are_sent_together_in_order() {
    assert_eq!(tool_prompts(), format!("{PYTOOL_PROMPT}{SYSTEM_PROMPT}{DOCMEM_PROMPT}"));
}

#[test]
fn each_prompt_appears_once() {
    let all = tool_prompts();
    for prompt in [PYTOOL_PROMPT, SYSTEM_PROMPT, DOCMEM_PROMPT] {
        assert_eq!(all.matches(prompt).count(), 1);
    }
}

#[test]
fn every_command_is_documented_as_a_python_signature() {
    let all = tool_prompts();
    for name in known_commands() {
        assert!(all.contains(&format!("def {name}(")), "{name} is not documented");
    }
}

#[test]
fn the_texts_are_the_browser_texts() {
    // Spot checks of the escapes the JavaScript template literals carried.
    assert!(PYTOOL_PROMPT.starts_with("\n# Tools and Commands\n"));
    assert!(PYTOOL_PROMPT.contains(r#"- Double quotes: `"hello\nworld"` (escape sequences processed: \n, \t, \\, \", etc.)"#));
    assert!(SYSTEM_PROMPT.contains("```pytool\nfinish(\"Rewrote the opening scene"));
    assert!(DOCMEM_PROMPT.contains(r"Query commands return text data below the label: `<command_name>:\ntext`"));
    assert!(DOCMEM_PROMPT.ends_with("    \"\"\"\n```\n"));
}
