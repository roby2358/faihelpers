//! Configuration: environment variables, loaded first from a .env file in the working
//! directory when one exists. Nothing has a default.

use std::path::PathBuf;

pub const DB_VAR: &str = "FAIHELPERS_DB";
pub const PORT_VAR: &str = "FAIHELPERS_PORT";
pub const KEY_VAR: &str = "OPENROUTER_API_KEY";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub db: PathBuf,
    pub port: u16,
    /// None when unset or empty; harness and chat starts are then refused.
    pub api_key: Option<String>,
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

/// Loads .env from the working directory into the environment; no file is not an error.
pub fn load_dotenv() -> Result<(), String> {
    match dotenvy::dotenv() {
        Ok(_) => Ok(()),
        Err(error) if error.not_found() => Ok(()),
        Err(error) => Err(format!("cannot read .env: {error}")),
    }
}
