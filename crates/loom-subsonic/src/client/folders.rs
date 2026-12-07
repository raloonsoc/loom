use std::sync::PoisonError;

use loom_domain::{MusicFolder, MusicFolderId};

use super::SubsonicClient;
use crate::SubsonicError;
use crate::library::MusicFoldersPayload;

const MUSIC_FOLDERS_ENDPOINT: &str = "getMusicFolders";
const MUSIC_FOLDER_PARAM: &str = "musicFolderId";

impl SubsonicClient {
    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails or the server sends an
    /// invalid identifier.
    pub fn music_folders(&self) -> Result<Vec<MusicFolder>, SubsonicError> {
        self.call::<MusicFoldersPayload>(MUSIC_FOLDERS_ENDPOINT, &[])?
            .into_folders()
    }

    pub fn set_music_folder(&self, folder: Option<MusicFolderId>) {
        *self
            .music_folder
            .write()
            .unwrap_or_else(PoisonError::into_inner) = folder;
    }

    pub(super) fn with_folder_scope<'a>(
        parameters: &mut Vec<(&'a str, &'a str)>,
        folder: Option<&'a MusicFolderId>,
    ) {
        if let Some(folder) = folder {
            parameters.push((MUSIC_FOLDER_PARAM, folder.as_ref()));
        }
    }
}
