//! R-86 Process lifecycle: the binary exits naming a missing required variable; with a .env file and no key it starts, reading its values from the file, and refuses runs; .env.secrets is read as well.

#[path = "../common/mod.rs"]
#[allow(dead_code)]
mod common;

use common::server::*;
use serde_json::json;

use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};

use faihelpers::server::Config;

fn workdir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn binary(dir: &PathBuf) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_faihelpers"));
    command.env_clear().current_dir(dir);
    command
}

#[test]
fn a_missing_variable_is_named() {
    let dir = workdir("r86-missing");
    let out = binary(&dir).env("FAIHELPERS_PORT", "0").output().unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("FAIHELPERS_DB is not set"));
    let out = binary(&dir).env("FAIHELPERS_DB", "x.db").output().unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("FAIHELPERS_PORT is not set"));
}

#[test]
fn config_reads_the_variables() {
    let lookup = |name: &str| match name {
        "FAIHELPERS_DB" => Some("a.db".to_string()),
        "FAIHELPERS_PORT" => Some("8137".to_string()),
        "OPENROUTER_API_KEY" => Some(String::new()),
        _ => None,
    };
    let config = Config::from_lookup(&lookup).unwrap();
    assert_eq!((config.db, config.port, config.api_key), (PathBuf::from("a.db"), 8137, None));
}

/// Starts the binary in dir and returns it with the address it reports listening on.
async fn started(dir: &PathBuf) -> (std::process::Child, std::net::SocketAddr) {
    let mut child = binary(dir).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
    let stdout = child.stdout.take().unwrap();
    let first = tokio::task::spawn_blocking(move || {
        let mut line = String::new();
        BufReader::new(stdout).read_line(&mut line).unwrap();
        line
    });
    let line = within(first).await.unwrap();
    let addr = line.trim().strip_prefix("listening on http://").unwrap_or_else(|| panic!("{line:?}")).parse().unwrap();
    (child, addr)
}

/// A variable that only .env.secrets supplies reaches the process: here the port, so the
/// test needs no key and makes no model call.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_secrets_file_is_read_beside_dot_env() {
    let dir = workdir("r86-secrets");
    std::fs::write(dir.join(".env"), "FAIHELPERS_DB=from-dotenv.db\n").unwrap();
    std::fs::write(dir.join(".env.secrets"), "FAIHELPERS_PORT=0\n").unwrap();
    let (mut child, addr) = started(&dir).await;
    let mut ws = connect(addr).await;
    assert_eq!(ws.ok("seed.list", json!({})).await, json!(["root-prompt"]));
    child.kill().unwrap();
    child.wait().unwrap();
}

#[test]
fn a_secrets_file_alone_is_not_enough() {
    let dir = workdir("r86-secrets-only");
    std::fs::write(dir.join(".env.secrets"), "OPENROUTER_API_KEY=k\n").unwrap();
    let out = binary(&dir).output().unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("FAIHELPERS_DB is not set"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn starts_from_dot_env_and_refuses_runs_without_a_key() {
    let dir = workdir("r86-dotenv");
    std::fs::write(dir.join(".env"), "FAIHELPERS_DB=from-dotenv.db\nFAIHELPERS_PORT=0\n").unwrap();
    std::fs::write(dir.join(".env.secrets"), "OPENROUTER_API_KEY=\n").unwrap();
    let (mut child, addr) = started(&dir).await;
    assert!(dir.join("from-dotenv.db").is_file());
    let mut ws = connect(addr).await;
    assert_eq!(ws.ok("seed.list", json!({})).await, json!(["root-prompt"]));
    ws.ok("tasks.create", json!({ "id": "work" })).await;
    assert_eq!(ws.err("tasks.start", start_args("work")).await, "OPENROUTER_API_KEY is not set");
    assert_eq!(ws.err("chat.start", json!({ "model": "m" })).await, "OPENROUTER_API_KEY is not set");
    child.kill().unwrap();
    child.wait().unwrap();
}
