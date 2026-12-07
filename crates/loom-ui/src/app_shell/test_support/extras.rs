use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use jiff::Timestamp;

use loom_domain::{
    AlbumId, Bookmark, DirectoryId, Folder, FolderContents, IdError, MusicFolder, MusicFolderId,
    PodcastChannel, PodcastChannelId, PodcastEpisode, PodcastEpisodeId, RadioStation,
    RadioStationId, ScanPermission, ScanStatus, Share, ShareId, ShareTarget, StationUrl,
    TrackCount, TrackId,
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
pub(in crate::app_shell) const SCAN_POLLS: u64 = 2;
pub(in crate::app_shell) const SCANNED_PER_POLL: u64 = 500;
const SHARE_URL_PREFIX: &str = "https://music.example.com/share/sh-";
const SHARE_ID_PREFIX: &str = "sh-";
pub(in crate::app_shell) const PODCAST_CHANNEL: &str = "Tech Weekly";
const PODCAST_CHANNEL_ID: &str = "pc-tech";
const PODCAST_EPISODE_ALBUM: &str = "album-0";
const PODCAST_EPISODE_LENGTH: Duration = Duration::from_mins(30);
const PODCAST_EPISODES: [(&str, &str, i64, Option<&str>); 3] = [
    (
        "ep-old",
        "Episode 1: Origins",
        1_767_225_600,
        Some("stream-old"),
    ),
    (
        "ep-new",
        "Episode 3: Futures",
        1_772_323_200,
        Some("stream-new"),
    ),
    ("ep-pending", "Episode 2: Present", 1_769_904_000, None),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app_shell) enum Refused {
    FolderBrowsing,
    Radio,
    Podcasts,
    Bookmarks,
    Sharing,
}

pub(in crate::app_shell) struct FakeExtras {
    pub(super) folders: Vec<MusicFolder>,
    chosen_folder: Mutex<Option<MusicFolderId>>,
    pub(super) refused: Vec<Refused>,
    bookmarks: Mutex<Vec<Bookmark>>,
    shared: Mutex<Vec<ShareTarget>>,
    scan_polls_left: Mutex<Option<u64>>,
    pub(super) scan_permission: ScanPermission,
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

    fn podcasts_refused(&self) -> Result<(), SubsonicError> {
        if self.refused.contains(&Refused::Podcasts) {
            return Err(SubsonicError::Server {
                code: ErrorCode::Generic,
                message: None,
            });
        }
        Ok(())
    }

    pub(super) fn podcast_channels(&self) -> Result<Vec<PodcastChannel>, SubsonicError> {
        self.podcasts_refused()?;
        Ok(vec![PodcastChannel {
            id: PodcastChannelId::try_from(PODCAST_CHANNEL_ID)?,
            title: PODCAST_CHANNEL.to_owned(),
            description: None,
            cover_art: None,
        }])
    }

    pub(super) fn podcast_episodes(
        &self,
        id: &PodcastChannelId,
    ) -> Result<Vec<PodcastEpisode>, SubsonicError> {
        self.podcasts_refused()?;
        if id.as_ref() != PODCAST_CHANNEL_ID {
            return Err(SubsonicError::Server {
                code: ErrorCode::NotFound,
                message: None,
            });
        }
        let mut episodes = PODCAST_EPISODES
            .into_iter()
            .map(podcast_episode)
            .collect::<Result<Vec<_>, _>>()?;
        PodcastEpisode::sort_newest_first(&mut episodes);
        Ok(episodes)
    }

    pub(super) fn newest_podcast_episodes(
        &self,
        count: u16,
    ) -> Result<Vec<PodcastEpisode>, SubsonicError> {
        let channel = PodcastChannelId::try_from(PODCAST_CHANNEL_ID)?;
        Ok(self
            .podcast_episodes(&channel)?
            .into_iter()
            .take(usize::from(count))
            .collect())
    }

    pub(super) fn podcast_episode(
        &self,
        id: &PodcastEpisodeId,
    ) -> Result<PodcastEpisode, SubsonicError> {
        let channel = PodcastChannelId::try_from(PODCAST_CHANNEL_ID)?;
        self.podcast_episodes(&channel)?
            .into_iter()
            .find(|episode| &episode.id == id)
            .ok_or(SubsonicError::Server {
                code: ErrorCode::NotFound,
                message: None,
            })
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

    pub(in crate::app_shell) fn saved_bookmarks(&self) -> Vec<Bookmark> {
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

    pub(in crate::app_shell) fn shared(&self) -> Vec<ShareTarget> {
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

fn podcast_episode(
    (id, title, published, stream): (&str, &str, i64, Option<&str>),
) -> Result<PodcastEpisode, SubsonicError> {
    let track = stream
        .map(|stream| -> Result<_, SubsonicError> {
            let mut track = FakeLibrary::tracks(&AlbumId::try_from(PODCAST_EPISODE_ALBUM)?)?
                .into_iter()
                .next()
                .ok_or(SubsonicError::Server {
                    code: ErrorCode::NotFound,
                    message: None,
                })?;
            track.id = TrackId::try_from(stream)?;
            track.title = title.to_owned();
            track.duration = Some(PODCAST_EPISODE_LENGTH);
            Ok(track)
        })
        .transpose()?;
    Ok(PodcastEpisode {
        id: PodcastEpisodeId::try_from(id)?,
        channel: Some(PodcastChannelId::try_from(PODCAST_CHANNEL_ID)?),
        title: title.to_owned(),
        published: Timestamp::from_second(published).ok(),
        duration: Some(PODCAST_EPISODE_LENGTH),
        track,
    })
}

pub(in crate::app_shell) fn share_url(index: usize) -> String {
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
