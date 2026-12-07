use std::sync::{Mutex, PoisonError};

use loom_cache::{CacheError, Database};
use loom_domain::{MusicFolderId, OutputDeviceId, ServerId, Settings};

pub trait SettingsStore: Send + Sync {
    /// # Errors
    ///
    /// Returns [`CacheError`] when the settings cannot be written.
    fn save(&self, settings: &Settings) -> Result<(), CacheError>;

    /// # Errors
    ///
    /// Returns [`CacheError`] when the chosen output cannot be written.
    fn save_output_device(&self, device: Option<&OutputDeviceId>) -> Result<(), CacheError>;

    /// # Errors
    ///
    /// Returns [`CacheError`] when the chosen music folder cannot be written.
    fn save_music_folder(
        &self,
        server: &ServerId,
        folder: Option<&MusicFolderId>,
    ) -> Result<(), CacheError>;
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

    fn save_music_folder(
        &self,
        server: &ServerId,
        folder: Option<&MusicFolderId>,
    ) -> Result<(), CacheError> {
        self.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .save_music_folder(server, folder)
    }
}
