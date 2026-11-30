//! Fai Helpers service. See docs/ONTOLOGY.md for the rules each module implements.

pub mod clock;
pub mod error;
pub mod focus;
pub mod node;
pub mod search;
pub mod store;
pub mod traverse;

pub use clock::{Clock, SystemClock};
pub use error::StoreError;
pub use focus::FocusRegistry;
pub use node::{Context, Node};
pub use search::{SearchHit, SearchMode, SearchResult};
pub use store::{Placement, Store};
pub use traverse::{Expansion, Visit};
