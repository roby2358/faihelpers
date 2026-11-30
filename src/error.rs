use thiserror::Error;

use crate::store::Placement;

fn side(placement: Placement) -> &'static str {
    match placement {
        Placement::After => "after",
        _ => "before",
    }
}

fn move_onto_self(placement: Placement) -> String {
    match placement {
        Placement::AppendChild => "Cannot move a node to be a child of itself".to_string(),
        _ => format!("Cannot move a node to be {} itself", side(placement)),
    }
}

fn move_into_own_subtree(placement: Placement, own_child: bool) -> &'static str {
    match (placement, own_child) {
        (Placement::AppendChild, _) => "Cannot move a node to be a child of one of its descendants",
        (_, true) => "Cannot move a node to be a sibling of its own child",
        (_, false) => "Cannot move a node to be a sibling of a descendant",
    }
}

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
    #[error("Cannot {} sibling of root node", side(*placement))]
    AnchorIsRoot { placement: Placement },
    #[error("Cannot move a node to be {} root node", side(*placement))]
    MoveBesideRoot { placement: Placement },
    #[error("Cannot update readonly node {id}")]
    Readonly { id: String },
    #[error("{}", move_onto_self(*placement))]
    MoveOntoSelf { placement: Placement },
    #[error("{}", move_into_own_subtree(*placement, *own_child))]
    MoveIntoOwnSubtree { placement: Placement, own_child: bool },
    #[error("Nodes {id} and {target} are in different docmems")]
    CrossDocmem { id: String, target: String },
    #[error("Start node and end node must have the same parent. Start node parent: {}, End node parent: {}", .start_parent.as_deref().unwrap_or("null"), .end_parent.as_deref().unwrap_or("null"))]
    DifferentParents { start_parent: Option<String>, end_parent: Option<String> },
    #[error("Cannot summarize root nodes")]
    SummaryOfRoot,
    #[error("Start node must come before or equal to end node in sibling order. Start index: {start_index}, End index: {end_index}")]
    RangeReversed { start_index: usize, end_index: usize },
    #[error("Cycle detected in parent chain at node {id}")]
    Cycle { id: String },
    #[error("pattern must be a non-empty string")]
    EmptyPattern,
    #[error("Invalid pattern: {message}")]
    InvalidPattern { message: String },
    #[error("Optimistic lock failed for node {id}: {}. The node was modified by another operation. Please read the current state and retry your update.", if *deleted { "Another agent deleted the node" } else { "Another agent changed the node. Review the operation and try again." })]
    OptimisticLock { id: String, deleted: bool },
    #[error("Database error: {0}")]
    Database(#[from] rusqlite::Error),
}

pub type Result<T> = std::result::Result<T, StoreError>;
