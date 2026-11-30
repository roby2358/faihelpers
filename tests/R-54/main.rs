//! R-54 Key stays home: no reply or event during a chat run and a harness run contains the OpenRouter key.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use common::*;
use serde_json::json;

use std::sync::{Arc, Mutex};

use faihelpers::model::RetryNoticeFn;
use faihelpers::server::launch;
use faihelpers::ModelSource;
use tokio_util::sync::CancellationToken;

const KEY: &str = "sk-or-v1-secret-test-key";

/// The scripted source holding a key, as the OpenRouter source does.
struct KeyedSource {
    key: String,
    inner: ScriptedSource,
}

impl ModelSource for KeyedSource {
    type Client = SharedScript;

    fn check(&self) -> Result<(), String> {
        assert!(!self.key.is_empty());
        self.inner.check()
    }

    fn client(&self, model: &str, notice: RetryNoticeFn, cancel: CancellationToken) -> Result<SharedScript, String> {
        self.inner.client(model, notice, cancel)
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_message_carries_the_key() {
    let client = Arc::new(ScriptedClient::new(vec![
        reply(&fenced("docmem_get_all_roots()"), 1, 1),
        reply("done", 1, 1),
        reply(&finish_done(), 1, 1),
    ]));
    let inner = ScriptedSource { client, models: Arc::new(Mutex::new(Vec::new())), has_key: true, notices: Arc::new(Mutex::new(Vec::new())) };
    let source = KeyedSource { key: KEY.to_string(), inner };
    let running = launch(memory_store(), source, step_clock(), web_dir(), 0).await.expect("launch");
    let mut ws = connect(running.addr).await;
    let mut seen = Vec::new();
    ws.ok("chat.start", json!({ "model": "test/model" })).await;
    ws.ok("chat.send", json!({ "text": "list the roots" })).await;
    ws.event_where("chat_status", |e| e["working"] == false).await;
    task_docmem(&mut ws, &["Do it"]).await;
    ws.ok("tasks.start", start_args("work")).await;
    ws.event_where("harness", |e| e["state"] == "stopped").await;
    for cmd in ["chat.status", "chat.transcript", "tasks.status", "tasks.log", "toml.export_all", "roots.list"] {
        seen.push(ws.ok(cmd, json!({})).await);
    }
    seen.extend(ws.kept());
    assert!(seen.len() > 20);
    for message in &seen {
        assert!(!message.to_string().contains(KEY), "the key was sent: {message}");
    }
    running.shutdown().await;
}
