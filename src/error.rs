use thiserror::Error;

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("Node {id} not found")]
    NotFound { id: String },
    #[error("A root id cannot be empty")]
    EmptyId,
    #[error("last is a reserved node reference and cannot be a node id")]
    ReservedId,
    #[error("Node {id} already exists")]
    IdTaken { id: String },
    #[error("Node {id} is a root and has no siblings")]
    AnchorIsRoot { id: String },
    #[error("Cannot update readonly node {id}")]
    Readonly { id: String },
    #[error("Cannot move node {id} onto itself")]
    MoveOntoSelf { id: String },
    #[error("Cannot move node {id} into its own subtree (target {target})")]
    MoveIntoOwnSubtree { id: String, target: String },
    #[error("Nodes {id} and {target} are in different docmems")]
    CrossDocmem { id: String, target: String },
    #[error("Start node {start} and end node {end} must have the same parent")]
    DifferentParents { start: String, end: String },
    #[error("Cannot summarize root node {id}")]
    SummaryOfRoot { id: String },
    #[error("Start node {start} comes after end node {end}")]
    RangeReversed { start: String, end: String },
    #[error("Cycle detected in parent chain at node {id}")]
    Cycle { id: String },
    #[error("A search pattern cannot be empty")]
    EmptyPattern,
    #[error("Invalid pattern: {message}")]
    InvalidPattern { message: String },
    #[error("Optimistic lock failed for node {id}: it was {} since it was read", if *deleted { "deleted" } else { "changed" })]
    OptimisticLock { id: String, deleted: bool },
    #[error("Database error: {0}")]
    Database(#[from] rusqlite::Error),
}

pub type Result<T> = std::result::Result<T, StoreError>;
