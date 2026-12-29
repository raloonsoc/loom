use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::Result;

const TEST_DIRECTORY_PREFIX: &str = "loom-app-test";

pub(crate) fn temporary_directory() -> Result<PathBuf> {
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let timestamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    Ok(std::env::temp_dir().join(format!(
        "{TEST_DIRECTORY_PREFIX}-{}-{timestamp}-{sequence}",
        std::process::id()
    )))
}
