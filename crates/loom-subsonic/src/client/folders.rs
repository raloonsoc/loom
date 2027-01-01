use std::sync::PoisonError;

use loom_domain::{DirectoryId, FolderContents, MusicFolder, MusicFolderId};

use super::SubsonicClient;
use crate::SubsonicError;
use crate::library::{DirectoryPayload, IndexesPayload, MusicFoldersPayload};

const MUSIC_FOLDERS_ENDPOINT: &str = "getMusicFolders";
const INDEXES_ENDPOINT: &str = "getIndexes";
const DIRECTORY_ENDPOINT: &str = "getMusicDirectory";
const ID_PARAM: &str = "id";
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

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails, including on servers
    /// that do not browse by folder, or the server sends an invalid identifier.
    pub fn folder_index(&self) -> Result<FolderContents, SubsonicError> {
        let folder = self.folder_scope();
        let mut parameters = Vec::new();
        Self::with_folder_scope(&mut parameters, folder.as_ref());

        self.call::<IndexesPayload>(INDEXES_ENDPOINT, &parameters)?
            .into_contents()
    }

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails, the directory is
    /// missing, or the server sends an invalid identifier.
    pub fn music_directory(&self, id: &DirectoryId) -> Result<FolderContents, SubsonicError> {
        self.call::<DirectoryPayload>(DIRECTORY_ENDPOINT, &[(ID_PARAM, id.as_ref())])?
            .into_contents()
    }

    pub fn set_music_folder(&self, folder: Option<MusicFolderId>) {
        *self
            .music_folder
            .write()
            .unwrap_or_else(PoisonError::into_inner) = folder;
    }

    #[must_use]
    pub fn music_folder(&self) -> Option<MusicFolderId> {
        self.folder_scope()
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
