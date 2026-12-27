mod podcasts;

pub use podcasts::PODCAST_CHANNEL;

use std::sync::{Mutex, PoisonError};

use loom_domain::{
    AlbumId, Bookmark, DirectoryId, Folder, FolderContents, IdError, MusicFolder, MusicFolderId,
    RadioStation, RadioStationId, ScanPermission, ScanStatus, Share, ShareId, ShareTarget,
    StationUrl, TrackCount, TrackId,
};
use loom_subsonic::{ErrorCode, SubsonicError};

use super::FakeLibrary;

const MUSIC_FOLDER: &str = "1";
pub const AUDIOBOOKS_FOLDER: &str = "2";
const MUSIC_FOLDER_NAME: &str = "Music";
const AUDIOBOOKS_FOLDER_NAME: &str = "Audiobooks";
const FOLDERS_SHARING_ALBUMS: usize = 2;
pub const ARTIST_DIRECTORY: &str = "Joni Mitchell";
pub const ALBUM_DIRECTORY: &str = "Blue";
pub const LOOSE_TRACKS: usize = 2;
const ARTIST_DIRECTORY_ID: &str = "dir-joni";
const ALBUM_DIRECTORY_ID: &str = "dir-blue";
const LOOSE_TRACKS_ALBUM: &str = "album-1";
const DIRECTORY_ALBUM: &str = "album-0";
pub const PLS_STATION: &str = "Jazz FM";
pub const PLS_STATION_URL: &str = "https://ice.example.com/jazz.pls";
const PLS_STATION_ID: &str = "st-jazz";
const DIRECT_STATION: &str = "News Radio";
const DIRECT_STATION_ID: &str = "st-news";
const DIRECT_STATION_URL: &str = "http://news.example.com:8000/live.mp3";
pub const SCAN_POLLS: u64 = 2;
pub const SCANNED_PER_POLL: u64 = 500;
const SHARE_URL_PREFIX: &str = "https://music.example.com/share/sh-";
const SHARE_ID_PREFIX: &str = "sh-";
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    FolderBrowsing,
    Radio,
    Podcasts,
    Bookmarks,
    Sharing,
}

pub struct FakeExtras {
    pub folders: Vec<MusicFolder>,
    chosen_folder: Mutex<Option<MusicFolderId>>,
    pub refused: Vec<Refused>,
    bookmarks: Mutex<Vec<Bookmark>>,
    shared: Mutex<Vec<ShareTarget>>,
    scan_polls_left: Mutex<Option<u64>>,
    pub scan_permission: ScanPermission,
}

impl Default for FakeExtras {
    fn default() -> Self {
        Self {
            folders: Vec::new(),
            chosen_folder: Mutex::default(),
            refused: Vec::new(),
            bookmarks: Mutex::default(),
            shared: Mutex::default(),
            scan_polls_left: Mutex::default(),
            scan_permission: ScanPermission::Allowed,
        }
    }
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

    pub fn chosen_folder(&self) -> Option<MusicFolderId> {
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
        if self.refused.contains(&Refused::FolderBrowsing) {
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
        if self.refused.contains(&Refused::Radio) {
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

    fn bookmarks_refused(&self) -> Result<(), SubsonicError> {
        if self.refused.contains(&Refused::Bookmarks) {
            return Err(SubsonicError::Server {
                code: ErrorCode::NotAuthorized,
                message: None,
            });
        }
        Ok(())
    }

    pub fn saved_bookmarks(&self) -> Vec<Bookmark> {
        self.bookmarks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(super) fn keep_bookmark(&self, bookmark: Bookmark) {
        let mut bookmarks = self
            .bookmarks
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        bookmarks.retain(|kept| kept.track != bookmark.track);
        bookmarks.push(bookmark);
    }

    pub(super) fn bookmarks(&self) -> Result<Vec<Bookmark>, SubsonicError> {
        self.bookmarks_refused()?;
        Ok(self.saved_bookmarks())
    }

    pub(super) fn save_bookmark(&self, bookmark: &Bookmark) -> Result<(), SubsonicError> {
        self.bookmarks_refused()?;
        self.keep_bookmark(bookmark.clone());
        Ok(())
    }

    pub(super) fn delete_bookmark(&self, track: &TrackId) -> Result<(), SubsonicError> {
        self.bookmarks_refused()?;
        self.bookmarks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|kept| &kept.track != track);
        Ok(())
    }

    pub fn shared(&self) -> Vec<ShareTarget> {
        self.shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(super) fn shares(&self) -> Result<Vec<Share>, SubsonicError> {
        if self.refused.contains(&Refused::Sharing) {
            return Err(SubsonicError::Server {
                code: ErrorCode::Generic,
                message: None,
            });
        }
        self.shared()
            .iter()
            .enumerate()
            .map(|(index, target)| share(index, target))
            .collect()
    }

    pub(super) fn create_share(
        &self,
        target: &ShareTarget,
    ) -> Result<Option<Share>, SubsonicError> {
        let mut shared = self.shared.lock().unwrap_or_else(PoisonError::into_inner);
        let index = shared.len();
        shared.push(target.clone());
        share(index, target).map(Some)
    }

    pub(super) fn scan_status(
        &self,
        tracks: Option<TrackCount>,
    ) -> Result<ScanStatus, SubsonicError> {
        if tracks.is_none() {
            return Err(SubsonicError::Server {
                code: ErrorCode::Generic,
                message: None,
            });
        }
        let mut polls_left = self
            .scan_polls_left
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        Ok(match *polls_left {
            Some(0) | None => {
                *polls_left = None;
                ScanStatus::Idle { tracks }
            }
            Some(left) => {
                *polls_left = Some(left - 1);
                ScanStatus::Scanning {
                    scanned: SCANNED_PER_POLL * (SCAN_POLLS - left + 1),
                }
            }
        })
    }

    pub(super) fn start_scan(&self) -> Result<ScanStatus, SubsonicError> {
        if self.scan_permission == ScanPermission::Denied {
            return Err(SubsonicError::Server {
                code: ErrorCode::NotAuthorized,
                message: None,
            });
        }
        *self
            .scan_polls_left
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(SCAN_POLLS);
        Ok(ScanStatus::Scanning { scanned: 0 })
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

#[must_use]
pub fn share_url(index: usize) -> String {
    format!("{SHARE_URL_PREFIX}{index}")
}

fn share(index: usize, target: &ShareTarget) -> Result<Share, SubsonicError> {
    Ok(Share {
        id: ShareId::try_from(format!("{SHARE_ID_PREFIX}{index}"))?,
        url: share_url(index),
        description: Some(target.as_ref().to_owned()),
        created: None,
        expires: None,
        visits: 0,
    })
}

fn folder(id: &str, name: &str) -> Result<Folder, SubsonicError> {
    Ok(Folder {
        id: DirectoryId::try_from(id)?,
        name: name.to_owned(),
    })
}
