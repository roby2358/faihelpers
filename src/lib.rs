//! Fai Helpers service. See docs/ONTOLOGY.md for the rules each module implements.

pub mod agent_loop;
pub mod chat;
pub mod clock;
pub mod commands;
pub mod error;
pub mod execute;
pub mod focus;
pub mod model;
pub mod node;
pub mod openrouter;
pub mod persist;
pub mod prompts;
pub mod pytool;
pub mod search;
pub mod seed;
pub mod store;
pub mod traverse;

pub use agent_loop::{run_agent, Nudge, Reason, RunError, RunFailure, RunOptions, RunResult};
pub use chat::{ChatView, Role};
pub use clock::{Clock, SystemClock};
pub use commands::{CommandResult, Memory, Router, Terminate, Workspace};
pub use model::{Blame, ModelClient, ModelError, ModelReply, Usage};
pub use execute::{execute_response, Execution, Reply};
pub use pytool::{Call, Extraction};
pub use error::StoreError;
pub use focus::FocusRegistry;
pub use node::{Context, Node};
pub use persist::TextMode;
pub use search::{SearchHit, SearchMode, SearchResult};
pub use store::{Placement, Store};
pub use traverse::{Expansion, Visit};
