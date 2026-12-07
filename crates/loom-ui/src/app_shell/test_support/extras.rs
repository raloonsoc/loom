use std::sync::{Mutex, PoisonError};

use loom_domain::{
    AlbumId, DirectoryId, Folder, FolderContents, IdError, MusicFolder, MusicFolderId,
    RadioStation, RadioStationId, StationUrl,
};
use loom_subsonic::{ErrorCode, SubsonicError};

use super::FakeLibrary;

const MUSIC_FOLDER: &str = "1";
pub(in crate::app_shell) const AUDIOBOOKS_FOLDER: &str = "2";
const MUSIC_FOLDER_NAME: &str = "Music";
const AUDIOBOOKS_FOLDER_NAME: &str = "Audiobooks";
const FOLDERS_SHARING_ALBUMS: usize = 2;
pub(in crate::app_shell) const ARTIST_DIRECTORY: &str = "Joni Mitchell";
pub(in crate::app_shell) const ALBUM_DIRECTORY: &str = "Blue";
pub(in crate::app_shell) const LOOSE_TRACKS: usize = 2;
const ARTIST_DIRECTORY_ID: &str = "dir-joni";
const ALBUM_DIRECTORY_ID: &str = "dir-blue";
const LOOSE_TRACKS_ALBUM: &str = "album-1";
const DIRECTORY_ALBUM: &str = "album-0";
pub(in crate::app_shell) const PLS_STATION: &str = "Jazz FM";
pub(in crate::app_shell) const PLS_STATION_URL: &str = "https://ice.example.com/jazz.pls";
const PLS_STATION_ID: &str = "st-jazz";
const DIRECT_STATION: &str = "News Radio";
const DIRECT_STATION_ID: &str = "st-news";
const DIRECT_STATION_URL: &str = "http://news.example.com:8000/live.mp3";

#[derive(Default)]
pub(in crate::app_shell) struct FakeExtras {
    pub(super) folders: Vec<MusicFolder>,
    chosen_folder: Mutex<Option<MusicFolderId>>,
    pub(super) without_folder_browsing: bool,
    pub(super) without_radio: bool,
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

    pub(super) fn directory(
        &self,
        id: Option<&DirectoryId>,
    ) -> Result<FolderContents, SubsonicError> {
        if self.without_folder_browsing {
            return Err(SubsonicError::Server {
                code: ErrorCode::Generic,
                message: None,
            });
        }
        match id.map(AsRef::as_ref) {
            None => Ok(FolderContents {
                folders: vec![folder(ARTIST_DIRECTORY_ID, ARTIST_DIRECTORY)?],
                tracks: Vec::new(),
            }),
            Some(ARTIST_DIRECTORY_ID) => Ok(FolderContents {
                folders: vec![folder(ALBUM_DIRECTORY_ID, ALBUM_DIRECTORY)?],
                tracks: FakeLibrary::tracks(&AlbumId::try_from(LOOSE_TRACKS_ALBUM)?)?
                    .into_iter()
                    .take(LOOSE_TRACKS)
                    .collect(),
            }),
            Some(ALBUM_DIRECTORY_ID) => Ok(FolderContents {
                folders: Vec::new(),
                tracks: FakeLibrary::tracks(&AlbumId::try_from(DIRECTORY_ALBUM)?)?,
            }),
            Some(_) => Err(SubsonicError::Server {
                code: ErrorCode::NotFound,
                message: None,
            }),
        }
    }

    pub(super) fn radio_stations(&self) -> Result<Vec<RadioStation>, SubsonicError> {
        if self.without_radio {
            return Err(SubsonicError::Server {
                code: ErrorCode::NotAuthorized,
                message: None,
            });
        }
        [
            (PLS_STATION_ID, PLS_STATION, PLS_STATION_URL),
            (DIRECT_STATION_ID, DIRECT_STATION, DIRECT_STATION_URL),
        ]
        .into_iter()
        .map(|(id, name, url)| {
            Ok(RadioStation {
                id: RadioStationId::try_from(id)?,
                name: name.to_owned(),
                stream_url: StationUrl::try_from(url).map_err(|_| SubsonicError::Server {
                    code: ErrorCode::Generic,
                    message: None,
                })?,
                homepage: None,
            })
        })
        .collect()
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

fn folder(id: &str, name: &str) -> Result<Folder, SubsonicError> {
    Ok(Folder {
        id: DirectoryId::try_from(id)?,
        name: name.to_owned(),
    })
}
