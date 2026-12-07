use std::sync::{Mutex, PoisonError};

use loom_domain::{IdError, MusicFolder, MusicFolderId};

const MUSIC_FOLDER: &str = "1";
pub(in crate::app_shell) const AUDIOBOOKS_FOLDER: &str = "2";
const MUSIC_FOLDER_NAME: &str = "Music";
const AUDIOBOOKS_FOLDER_NAME: &str = "Audiobooks";
const FOLDERS_SHARING_ALBUMS: usize = 2;

#[derive(Default)]
pub(in crate::app_shell) struct FakeExtras {
    pub(super) folders: Vec<MusicFolder>,
    chosen_folder: Mutex<Option<MusicFolderId>>,
}

impl FakeExtras {
    pub(super) fn with_folders() -> Result<Self, IdError> {
        Ok(Self {
            folders: vec![
                MusicFolder {
                    id: MusicFolderId::try_from(MUSIC_FOLDER)?,
                    name: MUSIC_FOLDER_NAME.to_owned(),
                },
                MusicFolder {
                    id: MusicFolderId::try_from(AUDIOBOOKS_FOLDER)?,
                    name: AUDIOBOOKS_FOLDER_NAME.to_owned(),
                },
            ],
            ..Self::default()
        })
    }

    pub(in crate::app_shell) fn chosen_folder(&self) -> Option<MusicFolderId> {
        self.chosen_folder
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(super) fn choose_folder(&self, folder: Option<MusicFolderId>) {
        *self
            .chosen_folder
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = folder;
    }

    pub(super) fn holds_album(&self, index: usize) -> bool {
        let Some(chosen) = self.chosen_folder() else {
            return true;
        };
        self.folders
            .iter()
            .position(|folder| folder.id == chosen)
            .is_none_or(|position| index % FOLDERS_SHARING_ALBUMS == position)
    }
}
