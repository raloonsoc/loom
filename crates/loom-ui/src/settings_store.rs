use std::sync::{Mutex, PoisonError};

use loom_cache::{CacheError, Database};
use loom_domain::{OutputDeviceId, Settings};

pub trait SettingsStore: Send + Sync {
    /// # Errors
    ///
    /// Returns [`CacheError`] when the settings cannot be written.
    fn save(&self, settings: &Settings) -> Result<(), CacheError>;

    /// # Errors
    ///
    /// Returns [`CacheError`] when the chosen output cannot be written.
    fn save_output_device(&self, device: Option<&OutputDeviceId>) -> Result<(), CacheError>;
}

impl SettingsStore for Mutex<Database> {
    fn save(&self, settings: &Settings) -> Result<(), CacheError> {
        self.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .save_settings(settings)
    }

    fn save_output_device(&self, device: Option<&OutputDeviceId>) -> Result<(), CacheError> {
        self.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .save_output_device(device)
    }
}
