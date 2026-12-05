use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

const TEMPORARY_DATABASE_PREFIX: &str = "loom-cache";
const DATABASE_EXTENSION: &str = "sqlite";

pub(crate) struct TemporaryDatabase {
    pub(crate) path: PathBuf,
}

impl TemporaryDatabase {
    #[must_use]
    pub(crate) fn new() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);

        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);

        Self {
            path: std::env::temp_dir().join(format!(
                "{TEMPORARY_DATABASE_PREFIX}-{}-{unique}.{DATABASE_EXTENSION}",
                std::process::id()
            )),
        }
    }
}

impl Default for TemporaryDatabase {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for TemporaryDatabase {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}
