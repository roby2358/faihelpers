//! The service binary: configuration from the environment (and .env, .env.secrets), the store, then the
//! server until Ctrl-C.

use std::path::PathBuf;

use faihelpers::openrouter::OpenRouterSource;
use faihelpers::server::{self, config, Config};
use faihelpers::{Store, SystemClock};

/// The web UI's static files, relative to the working directory.
const WEB_DIR: &str = "web";

#[tokio::main]
async fn main() {
    if let Err(message) = run().await {
        eprintln!("faihelpers: {message}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), String> {
    config::load_dotenv()?;
    let config = Config::from_lookup(&|name| std::env::var(name).ok())?;
    let store = Store::open(&config.db, Box::new(SystemClock)).map_err(|e| e.to_string())?;
    let source = OpenRouterSource::new(config.api_key.clone());
    let running = server::launch(store, source, Box::new(SystemClock), PathBuf::from(WEB_DIR), config.port).await?;
    println!("listening on http://{}", running.addr);
    tokio::signal::ctrl_c().await.map_err(|e| e.to_string())?;
    running.shutdown().await;
    Ok(())
}
