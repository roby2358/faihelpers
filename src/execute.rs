//! Validate, then execute: the calls of one model response, run through a router.

use crate::commands::{available, Router, Terminate, Workspace};
use crate::pytool::{extract, Call};

/// How one response's calls came out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Execution {
    /// The response had no calls and no parse errors.
    ToolLess,
    /// The cancel check fired before a call; outputs of calls already run are dropped.
    Cancelled,
    /// The one user-role message to record, and whether the run ends.
    Replied(Reply),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub text: String,
    pub terminate: Option<Terminate>,
    pub summary: Option<String>,
    /// A command other than suspend or finish succeeded.
    pub work_done: bool,
    /// The ids docmem_create calls of this response created, in order.
    pub created_roots: Vec<String>,
}

impl Reply {
    fn refusal(text: String) -> Reply {
        Reply { text, terminate: None, summary: None, work_done: false, created_roots: Vec::new() }
    }
}

fn error_output(name: &str, message: &str) -> String {
    format!("error {name}: {message}")
}

/// Parses every pytool block of the response; runs nothing if any block failed or any
/// name is unknown; otherwise runs the calls in order until one fails.
pub fn execute_response(
    response: &str,
    router: &mut Router,
    workspace: &mut Workspace,
    cancelled: &dyn Fn() -> bool,
) -> Execution {
    let extraction = extract(response);
    if extraction.calls.is_empty() && extraction.parse_errors.is_empty() {
        return Execution::ToolLess;
    }
    if !extraction.parse_errors.is_empty() {
        let outputs: Vec<String> = extraction
            .parse_errors
            .iter()
            .map(|message| error_output("pytool", &format!("parse error: {message}")))
            .collect();
        return Execution::Replied(Reply::refusal(outputs.join("\n\n")));
    }
    let unknown = unknown_names(&extraction.calls, router);
    if !unknown.is_empty() {
        let message = format!("unknown function(s): {}. Available: {}", unknown.join(", "), available());
        return Execution::Replied(Reply::refusal(error_output("pytool", &message)));
    }
    run_calls(&extraction.calls, router, workspace, cancelled)
}

/// Each unknown name once, in order of first appearance.
fn unknown_names<'a>(calls: &'a [Call], router: &Router) -> Vec<&'a str> {
    let mut unknown: Vec<&str> = Vec::new();
    for call in calls.iter().filter(|c| !router.is_known(&c.name)) {
        if !unknown.contains(&call.name.as_str()) {
            unknown.push(&call.name);
        }
    }
    unknown
}

fn run_calls(calls: &[Call], router: &mut Router, workspace: &mut Workspace, cancelled: &dyn Fn() -> bool) -> Execution {
    router.begin_response();
    let mut outputs: Vec<String> = Vec::new();
    let mut terminate: Option<(Terminate, Option<String>)> = None;
    let mut work_done = false;
    let mut created_roots = Vec::new();
    for call in calls {
        if cancelled() {
            return Execution::Cancelled;
        }
        let result = router.run(workspace, call);
        if !result.success {
            outputs.push(error_output(&call.name, &result.result));
            if let Some((stood, _)) = terminate.take() {
                let last = outputs.last_mut().expect("the failure was just pushed");
                last.push_str(&format!(" ({} cancelled)", stood.name()));
            }
            break;
        }
        outputs.push(result.result);
        created_roots.extend(result.created_root);
        match result.terminate {
            Some(kind) => terminate = Some((kind, result.summary)),
            None => work_done = true,
        }
    }
    let (terminate, summary) = terminate.map_or((None, None), |(kind, summary)| (Some(kind), summary));
    Execution::Replied(Reply { text: outputs.join("\n\n"), terminate, summary, work_done, created_roots })
}
