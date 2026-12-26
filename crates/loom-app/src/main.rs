#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod logging;
mod self_update;
mod storage;
mod window;

use anyhow::Result;

fn main() -> Result<()> {
    let logs_directory = logging::logs_directory()?;
    let _worker_guard = logging::init(&logs_directory)?;

    tracing::info!(version = env!("CARGO_PKG_VERSION"), "loom started");
    tracing::debug!("debug logging is enabled");

    let storage = storage::open()?;
    window::run(storage)?;

    Ok(())
}
