//! The focus registry: in memory, beside the store, one focus node at most per docmem.

use std::collections::HashMap;

use crate::error::Result;
use crate::store::Store;

pub struct FocusRegistry {
    by_root: HashMap<String, String>,
}

impl FocusRegistry {
    pub fn new() -> FocusRegistry {
        FocusRegistry { by_root: HashMap::new() }
    }

    pub fn set(&mut self, root_id: &str, node_id: &str) {
        self.by_root.insert(root_id.to_string(), node_id.to_string());
    }

    pub fn get(&self, root_id: &str) -> Option<&str> {
        self.by_root.get(root_id).map(String::as_str)
    }

    pub fn clear(&mut self, root_id: &str) {
        self.by_root.remove(root_id);
    }

    /// The node a reader of the docmem starts from: the focus node, or the root when no
    /// focus is set or the focus node no longer exists, in which case the entry is cleared.
    pub fn resolve(&mut self, store: &Store, root_id: &str) -> Result<String> {
        let Some(node_id) = self.get(root_id).map(str::to_string) else {
            return Ok(root_id.to_string());
        };
        if store.find(&node_id)?.is_some() {
            return Ok(node_id);
        }
        self.clear(root_id);
        Ok(root_id.to_string())
    }
}

impl Default for FocusRegistry {
    fn default() -> FocusRegistry {
        FocusRegistry::new()
    }
}
