#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod logging;
mod self_update;
mod storage;
#[cfg(test)]
mod test_support;
mod window;

use anyhow::Result;
use loom_cache::DataScope;

const DATA_SCOPE: DataScope = if cfg!(debug_assertions) {
    DataScope::Development
} else {
    DataScope::Installed
};

fn main() -> Result<()> {
    let logs_directory = logging::logs_directory(DATA_SCOPE)?;
    let _worker_guard = logging::init(&logs_directory)?;

    tracing::info!(version = env!("CARGO_PKG_VERSION"), "loom started");
    tracing::debug!("debug logging is enabled");

    let storage = storage::open(DATA_SCOPE)?;
    window::run(storage)?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{DATA_SCOPE, DataScope};

    #[cfg(debug_assertions)]
    #[test]
    fn debug_builds_use_the_development_data() {
        assert_eq!(DATA_SCOPE, DataScope::Development);
    }

    #[cfg(not(debug_assertions))]
    #[test]
    fn release_builds_use_the_installed_data() {
        assert_eq!(DATA_SCOPE, DataScope::Installed);
    }
}
