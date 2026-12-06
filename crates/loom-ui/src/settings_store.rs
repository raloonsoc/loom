use std::sync::{Mutex, PoisonError};

use loom_cache::{CacheError, Database};
use loom_domain::Settings;

pub trait SettingsStore: Send + Sync {
    /// # Errors
    ///
    /// Returns [`CacheError`] when the settings cannot be written.
    fn save(&self, settings: &Settings) -> Result<(), CacheError>;
}

impl SettingsStore for Mutex<Database> {
    fn save(&self, settings: &Settings) -> Result<(), CacheError> {
        self.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .save_settings(settings)
    }
}
