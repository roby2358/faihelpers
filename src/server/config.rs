//! Configuration: environment variables, loaded first from two files in the working directory
//! when they exist: .env for settings and .env.secrets for the key. Nothing has a default.

use std::path::PathBuf;

pub const DB_VAR: &str = "FAIHELPERS_DB";
pub const PORT_VAR: &str = "FAIHELPERS_PORT";
pub const KEY_VAR: &str = "OPENROUTER_API_KEY";

#[derive(Clone, PartialEq, Eq)]
pub struct Config {
    pub db: PathBuf,
    pub port: u16,
    /// None when unset or empty; harness and chat starts are then refused.
    pub api_key: Option<String>,
}

/// Debug output shows whether the key is set, never the key.
impl std::fmt::Debug for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let key = if self.api_key.is_some() { "<set>" } else { "<unset>" };
        f.debug_struct("Config").field("db", &self.db).field("port", &self.port).field("api_key", &format_args!("{key}")).finish()
    }
}

impl Config {
    /// Reads the variables through lookup; a missing or empty required one is an error naming it.
    pub fn from_lookup(lookup: &dyn Fn(&str) -> Option<String>) -> Result<Config, String> {
        let db = required(lookup, DB_VAR)?;
        let port = required(lookup, PORT_VAR)?;
        let port = port.trim().parse::<u16>().map_err(|_| format!("{PORT_VAR} must be a port number, got {port:?}"))?;
        let api_key = lookup(KEY_VAR).filter(|key| !key.trim().is_empty());
        Ok(Config { db: PathBuf::from(db), port, api_key })
    }
}

fn required(lookup: &dyn Fn(&str) -> Option<String>, name: &str) -> Result<String, String> {
    lookup(name).filter(|value| !value.trim().is_empty()).ok_or_else(|| format!("{name} is not set"))
}

/// Settings file and secrets file, both read from the working directory.
pub const ENV_FILES: [&str; 2] = [".env", ".env.secrets"];

/// Loads each of ENV_FILES into the environment; a missing file is not an error. A variable
/// already set in the environment, or by an earlier file, is left as it is.
pub fn load_dotenv() -> Result<(), String> {
    for name in ENV_FILES {
        match dotenvy::from_filename(name) {
            Ok(_) => {}
            Err(error) if error.not_found() => {}
            Err(error) => return Err(format!("cannot read {name}: {error}")),
        }
    }
    Ok(())
}
