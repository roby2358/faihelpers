//! Fai Helpers service. See docs/ONTOLOGY.md for the rules each module implements.

pub mod clock;
pub mod error;
pub mod node;
pub mod store;

pub use clock::{Clock, SystemClock};
pub use error::StoreError;
pub use node::{Context, Node};
pub use store::{Placement, Store};
