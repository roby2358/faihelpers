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
    #[error("Optimistic lock failed for node {id}: it was {} since it was read", if *deleted { "deleted" } else { "changed" })]
    OptimisticLock { id: String, deleted: bool },
    #[error("Database error: {0}")]
    Database(#[from] rusqlite::Error),
}

pub type Result<T> = std::result::Result<T, StoreError>;
