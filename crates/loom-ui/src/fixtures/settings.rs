use super::connector::SERVER_ID;
use super::connector::USERNAME;
use super::connector::VALID_URL;
use crate::SettingsStore;
use loom_cache::CacheError;
use loom_domain::{
    CredentialKind, MusicFolderId, OutputDeviceId, Server, ServerId, ServerUrl, Settings,
};
use std::error::Error;
use std::sync::{Mutex, PoisonError};

#[derive(Default)]
pub struct MemorySettings {
    saved: Mutex<Option<Settings>>,
    output_device: Mutex<Option<OutputDeviceId>>,
    music_folders: Mutex<Vec<(ServerId, Option<MusicFolderId>)>>,
}

impl MemorySettings {
    pub fn saved(&self) -> Option<Settings> {
        *self.saved.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn saved_output_device(&self) -> Option<OutputDeviceId> {
        self.output_device
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn saved_music_folders(&self) -> Vec<(ServerId, Option<MusicFolderId>)> {
        self.music_folders
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl SettingsStore for MemorySettings {
    fn save(&self, settings: &Settings) -> Result<(), CacheError> {
        *self.saved.lock().unwrap_or_else(PoisonError::into_inner) = Some(*settings);
        Ok(())
    }

    fn save_output_device(&self, device: Option<&OutputDeviceId>) -> Result<(), CacheError> {
        *self
            .output_device
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = device.cloned();
        Ok(())
    }

    fn save_music_folder(
        &self,
        server: &ServerId,
        folder: Option<&MusicFolderId>,
    ) -> Result<(), CacheError> {
        self.music_folders
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((server.clone(), folder.cloned()));
        Ok(())
    }
}

/// # Errors
///
/// Returns an error if the fixed server ID or URL is invalid.
pub fn saved_server() -> Result<Server, Box<dyn Error>> {
    Ok(Server {
        id: ServerId::try_from(SERVER_ID)?,
        url: ServerUrl::try_from(VALID_URL)?,
        username: USERNAME.to_owned(),
        credential_kind: CredentialKind::Password,
        music_folder: None,
    })
}
