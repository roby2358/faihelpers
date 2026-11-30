//! Seed docmems: docmems whose content ships with the program, created when absent and
//! restored on request.

use crate::error::{Result, StoreError};
use crate::store::Store;

/// A seed docmem: its root id and its shipped content in the TOML interchange format.
pub struct SeedDocmem {
    pub root_id: &'static str,
    pub toml: &'static str,
}

/// The seed docmem holding the base system prompt.
pub const ROOT_PROMPT_ID: &str = "root-prompt";

pub const SEEDS: &[SeedDocmem] = &[SeedDocmem { root_id: ROOT_PROMPT_ID, toml: include_str!("seeds/root-prompt.toml") }];

impl Store {
    /// Creates each seed docmem whose root is absent; one that exists is left as it is.
    pub fn seed(&mut self) -> Result<()> {
        for seed in SEEDS {
            if self.find(seed.root_id)?.is_none() {
                self.import_toml(seed.toml)?;
            }
        }
        Ok(())
    }

    /// Replaces a seed docmem's tree with its shipped content in one transaction.
    pub fn reseed(&mut self, root_id: &str) -> Result<()> {
        let seed = SEEDS
            .iter()
            .find(|s| s.root_id == root_id)
            .ok_or_else(|| StoreError::NotASeed { id: root_id.to_string() })?;
        self.import_toml(seed.toml)?;
        Ok(())
    }
}
