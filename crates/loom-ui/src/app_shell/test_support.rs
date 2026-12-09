mod extras;

use std::collections::HashMap;
use std::error::Error;
use std::num::{NonZeroU32, NonZeroU64};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, PoisonError};

use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AnyWindowHandle, AppContext, Bounds, ElementId, Entity, Pixels, Subscription, TestAppContext,
    VisualTestContext, WindowOptions,
};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, SystemTime};

use loom_audio::{Command, EngineError, OutputError};
use loom_cache::{CacheError, CoverArtStore, LyricsMatch, PendingScrobble, PendingScrobbleId};
use loom_domain::{
    Album, AlbumDetail, AlbumId, AlbumMetadata, Artist, ArtistCredits, ArtistDetail, ArtistId,
    ArtistInfo, Bookmark, CoverArtId, CredentialKind, Credentials, CreditedArtist, DirectoryId,
    DiscTitle, ExplicitStatus, Favorite, FolderContents, Genre, LibraryItems, Lyrics, MusicFolder,
    MusicFolderId, NowPlaying, OutputConnection, OutputDevice, OutputDeviceId, OutputDevices,
    OutputKind, PlaybackEvent, Playlist, PlaylistDetail, PlaylistId, PlaylistVisibility,
    PodcastChannel, PodcastChannelId, PodcastEpisode, PodcastEpisodeId, RadioStation, Rating,
    ReleaseDate, ReleaseType, ReplayGain, SavedQueue, ScanPermission, ScanStatus, SearchQuery,
    Server, ServerId, ServerUrl, Settings, Share, ShareTarget, StartView, Submission, Track,
    TrackCount, TrackFormat, TrackId, TrackOrigin,
};
use loom_os::{RequestSender, request_channel};
use loom_subsonic::{
    AlbumListType, ErrorCode, Page, PlaylistChanges, RandomSongFilter, RequestError, SearchPages,
    SongCount, StarTarget, SubsonicError,
};

pub(super) use self::extras::{
    ALBUM_DIRECTORY, ARTIST_DIRECTORY, AUDIOBOOKS_FOLDER, FakeExtras, LOOSE_TRACKS, PLS_STATION,
    PLS_STATION_URL, PODCAST_CHANNEL, Refused, SCAN_POLLS, SCANNED_PER_POLL, share_url,
};
use super::album_detail::AlbumPage;
use super::album_grid::card_id;
use super::library::LibraryContent;
use super::{AppShell, Screen, Startup};
use crate::keymap::bind_keys;
use crate::lyrics_index::LyricsIndex;
use crate::music_library::MusicLibrary;
use crate::playback::{Playback, PlaybackControl};
use crate::playlist_covers::PlaylistCovers;
use crate::scrobble_backlog::ScrobbleBacklog;
use crate::server_connector::{ConnectError, ServerConnector, Session};
use crate::settings_store::SettingsStore;
use crate::system_media::{MediaSessionPort, SystemMedia};
use crate::updater::Updater;

pub(super) const VALID_URL: &str = "https://music.example.com";
pub(super) const UNREACHABLE_URL: &str = "https://offline.example.com";
pub(super) const USERNAME: &str = "alice";
pub(super) const PASSWORD: &str = "correct horse";
pub(super) const WRONG_PASSWORD: &str = "wrong horse";
pub(super) const API_KEY: &str = "nd-9f8e7d6c5b4a";
pub(super) const WRONG_API_KEY: &str = "nd-revoked";
pub(super) const SERVER_ID: &str = "server-1";
const DEFAULT_ALBUM_COUNT: usize = 3;
const HTTP_SERVER_ERROR: u16 = 500;
const HTTP_NOT_FOUND: u16 = 404;
pub(super) const LIBRARY_TRACKS: u64 = 12_482;
pub(super) const DUET_PARTNER: &str = "Duet Partner";
pub(super) const REISSUE_DISC_TITLES: [&str; 2] = ["The Album", "Demos"];
pub(super) const REISSUE_ORIGINAL_YEAR: u16 = 1950;
pub(super) const REISSUE_LABEL: &str = "Reprise";
const FIRST_DISC_TRACKS: u32 = 3;
pub(super) const DUET_PARTNER_ID: &str = "artist-duet-partner";
pub(super) const ALBUM_GENRES: [&str; 3] = ["Folk", "Jazz", "Rock"];
const FIRST_ALBUM_YEAR: u16 = 1960;
const ALBUM_YEAR_SPAN: usize = 50;
pub(super) const MIX_SONGS: usize = 4;
pub(super) const MIX_ARTIST_PREFIX: &str = "Mix Artist ";
const MIX_TRACK_PREFIX: &str = "mix-track-";
pub(super) const ARTIST_BIOGRAPHY: &str = "A songwriter from the prairies.";
pub(super) const SIMILAR_ARTIST: usize = 1;
pub(super) const FAKE_ARTISTS: usize = 12;
pub(super) const TRACKS_PER_ALBUM: usize = 5;
pub(super) const FIRST_ALBUM_TITLE: &str = "Album 00000";
pub(super) const FEATURING_TRACK: usize = 1;
pub(super) const FEATURED_ARTIST: &str = "Guest";
pub(super) const LONG_TRACK_TITLE: &str =
    "A Remarkably Long Song Title That Never Fits The Player Bar Or A Narrow Now Playing Column";
pub(super) const STARRED_TRACK: usize = 3;
pub(super) const ALBUM_WITH_ARTIST_ART: usize = 0;
pub(super) const ALBUM_WITHOUT_ARTIST_ART: usize = 1;
pub(super) const ALBUM_WITH_MISSING_ARTIST: usize = 2;
pub(super) const STARRED_ALBUM: usize = 1;
pub(super) const LONG_PLAYLIST: usize = 0;
pub(super) const LONG_PLAYLIST_TRACKS: usize = 300;
const SHORT_PLAYLIST_TRACKS: usize = 3;
const PLAYLIST_OWNER: &str = "alice";
const ARTIST_ID_PREFIX: &str = "artist-";
const ARTIST_COVER_PREFIX: &str = "artist-cover-";
const TRACK_SECONDS: u64 = 180;
const TRACK_COVER_PREFIX: &str = "track-cover-";
const COVERS_DIRECTORY_PREFIX: &str = "loom-ui-covers";
const ONE_PIXEL_PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0xB8, 0x60, 0x60, 0xF0,
    0x1F, 0x00, 0x05, 0x34, 0x02, 0x30, 0x85, 0xE7, 0x51, 0xA2, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45,
    0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum FavoriteReplies {
    #[default]
    Accept,
    Reject,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TrackTitles {
    Numbered,
    Long,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AlbumKind {
    Solo,
    Duet,
    Reissue,
}

pub(super) struct FakeLibrary {
    album_count: AtomicUsize,
    cover_fetches: Mutex<HashMap<CoverArtId, usize>>,
    missing_cover_fetches: usize,
    favorite_replies: FavoriteReplies,
    favorite_changes: Mutex<Vec<(StarTarget, Favorite)>>,
    rating_changes: Mutex<Vec<(StarTarget, Rating)>>,
    track_covers: bool,
    titles: TrackTitles,
    kind: AlbumKind,
    lyrics: Option<Lyrics>,
    lyrics_requests: Mutex<Vec<TrackId>>,
    search_requests: Mutex<Vec<SearchQuery>>,
    album_requests: Mutex<Vec<AlbumListType>>,
    failing_lists: Vec<AlbumListType>,
    first_album_release: Option<ReleaseDate>,
    genres_available: bool,
    track_count: Option<TrackCount>,
    last_fm: bool,
    playlists: Mutex<Vec<PlaylistDetail>>,
    scrobbles: Mutex<Vec<(TrackId, Submission)>>,
    offline: AtomicBool,
    server_queue: Mutex<Option<SavedQueue>>,
    queue_saves: Mutex<Vec<SavedQueue>>,
    pub(super) extras: FakeExtras,
}

impl FakeLibrary {
    pub(super) fn with_albums(album_count: usize) -> Self {
        Self {
            album_count: AtomicUsize::new(album_count),
            cover_fetches: Mutex::new(HashMap::new()),
            missing_cover_fetches: 0,
            favorite_replies: FavoriteReplies::Accept,
            favorite_changes: Mutex::default(),
            rating_changes: Mutex::default(),
            track_covers: false,
            titles: TrackTitles::Numbered,
            kind: AlbumKind::Solo,
            lyrics: None,
            lyrics_requests: Mutex::default(),
            search_requests: Mutex::default(),
            album_requests: Mutex::default(),
            failing_lists: Vec::new(),
            first_album_release: None,
            genres_available: true,
            track_count: NonZeroU64::new(LIBRARY_TRACKS).map(TrackCount),
            last_fm: true,
            playlists: Mutex::new(Self::initial_playlists().unwrap_or_default()),
            scrobbles: Mutex::default(),
            offline: AtomicBool::new(false),
            server_queue: Mutex::default(),
            queue_saves: Mutex::default(),
            extras: FakeExtras::default(),
        }
    }

    pub(super) fn without_folder_browsing() -> Self {
        let mut library = Self::default();
        library.extras.refused.push(Refused::FolderBrowsing);
        library
    }

    pub(super) fn with_bookmark(bookmark: Bookmark) -> Self {
        let library = Self::default();
        library.extras.keep_bookmark(bookmark);
        library
    }

    pub(super) fn without_bookmarks() -> Self {
        let mut library = Self::default();
        library.extras.refused.push(Refused::Bookmarks);
        library
    }

    pub(super) fn for_a_listener() -> Self {
        let mut library = Self::default();
        library.extras.scan_permission = ScanPermission::Denied;
        library
    }

    pub(super) fn without_sharing() -> Self {
        let mut library = Self::default();
        library.extras.refused.push(Refused::Sharing);
        library
    }

    pub(super) fn without_podcasts() -> Self {
        let mut library = Self::default();
        library.extras.refused.push(Refused::Podcasts);
        library
    }

    pub(super) fn without_radio() -> Self {
        let mut library = Self::default();
        library.extras.refused.push(Refused::Radio);
        library
    }

    pub(super) fn with_music_folders() -> Self {
        Self {
            extras: FakeExtras::with_folders().unwrap_or_default(),
            ..Self::default()
        }
    }

    fn initial_playlists() -> Result<Vec<PlaylistDetail>, SubsonicError> {
        [LONG_PLAYLIST_TRACKS, SHORT_PLAYLIST_TRACKS]
            .into_iter()
            .enumerate()
            .map(|(index, count)| {
                let tracks = (0..count)
                    .map(|number| Self::playlist_track(index, number))
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(PlaylistDetail {
                    playlist: Self::playlist_header(
                        PlaylistId::try_from(format!("playlist-{index}"))?,
                        format!("Playlist {index}"),
                        &tracks,
                    ),
                    tracks,
                })
            })
            .collect()
    }

    pub(super) fn playlist_track(playlist: usize, number: usize) -> Result<Track, SubsonicError> {
        Ok(Track {
            id: TrackId::try_from(format!("playlist-{playlist}-track-{number}"))?,
            title: format!("Song {number}"),
            album: Some(format!("Album {number}")),
            album_id: Some(AlbumId::try_from(format!("album-{number}"))?),
            artists: ArtistCredits::from(CreditedArtist {
                id: Some(ArtistId::try_from(format!("{ARTIST_ID_PREFIX}{number}"))?),
                name: format!("Artist {number}"),
            }),
            album_artists: ArtistCredits::default(),
            contributors: Vec::new(),
            track_number: None,
            disc_number: None,
            year: None,
            genre: None,
            duration: Some(Duration::from_secs(TRACK_SECONDS)),
            cover_art: None,
            rating: Rating::Unrated,
            favorite: Favorite::Unstarred,
            replay_gain: ReplayGain::default(),
            format: TrackFormat::default(),
            last_played: None,
            origin: TrackOrigin::Library,
        })
    }

    fn playlist_header(id: PlaylistId, name: String, tracks: &[Track]) -> Playlist {
        Playlist {
            id,
            name,
            owner: Some(PLAYLIST_OWNER.to_owned()),
            comment: None,
            track_count: u32::try_from(tracks.len()).unwrap_or(u32::MAX),
            duration: tracks.iter().filter_map(|track| track.duration).sum(),
            cover_art: None,
            visibility: PlaylistVisibility::Private,
        }
    }

    fn track_by_id(id: &TrackId) -> Result<Track, SubsonicError> {
        let (album, number) = id
            .as_ref()
            .rsplit_once("-track-")
            .ok_or(SubsonicError::Server {
                code: ErrorCode::NotFound,
                message: None,
            })?;
        let number: usize = number.parse().unwrap_or_default();
        Self::tracks(&AlbumId::try_from(album)?)?
            .into_iter()
            .nth(number)
            .map(|track| Track {
                id: id.clone(),
                ..track
            })
            .ok_or(SubsonicError::Server {
                code: ErrorCode::NotFound,
                message: None,
            })
    }

    fn edit_playlist(
        &self,
        id: &PlaylistId,
        edit: impl FnOnce(&mut PlaylistDetail) -> Result<(), SubsonicError>,
    ) -> Result<(), SubsonicError> {
        let mut playlists = self
            .playlists
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let detail = playlists
            .iter_mut()
            .find(|detail| detail.playlist.id == *id)
            .ok_or(SubsonicError::Server {
                code: ErrorCode::NotFound,
                message: None,
            })?;
        edit(detail)?;
        detail.playlist = Self::playlist_header(
            detail.playlist.id.clone(),
            detail.playlist.name.clone(),
            &detail.tracks,
        );
        Ok(())
    }

    fn album_count(&self) -> usize {
        self.album_count.load(Ordering::SeqCst)
    }

    pub(super) fn add_album(&self) {
        self.album_count.fetch_add(1, Ordering::SeqCst);
    }

    pub(super) fn stored_playlists(&self) -> Vec<PlaylistDetail> {
        self.playlists
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(super) fn without_genres() -> Self {
        Self {
            genres_available: false,
            ..Self::default()
        }
    }

    pub(super) fn without_scan_status() -> Self {
        Self {
            track_count: None,
            ..Self::default()
        }
    }

    pub(super) fn covers_missing_for(fetches: usize) -> Self {
        Self {
            missing_cover_fetches: fetches,
            ..Self::with_albums(1)
        }
    }

    pub(super) fn failing_lists(lists: Vec<AlbumListType>) -> Self {
        Self {
            failing_lists: lists,
            ..Self::default()
        }
    }

    pub(super) fn first_album_released(release: ReleaseDate) -> Self {
        Self {
            first_album_release: Some(release),
            ..Self::default()
        }
    }

    pub(super) fn without_last_fm() -> Self {
        Self {
            last_fm: false,
            ..Self::default()
        }
    }

    fn mix(&self) -> Result<Vec<Track>, SubsonicError> {
        if !self.last_fm {
            return Ok(Vec::new());
        }
        (0..MIX_SONGS)
            .map(|number| {
                Ok(Track {
                    id: TrackId::try_from(format!("{MIX_TRACK_PREFIX}{number}"))?,
                    artists: ArtistCredits::from(CreditedArtist {
                        id: None,
                        name: format!("{MIX_ARTIST_PREFIX}{number}"),
                    }),
                    ..Self::playlist_track(0, number)?
                })
            })
            .collect()
    }

    pub(super) fn album_genre(index: usize) -> &'static str {
        ALBUM_GENRES[index % ALBUM_GENRES.len()]
    }

    pub(super) fn album_year(index: usize) -> u16 {
        FIRST_ALBUM_YEAR + u16::try_from(index % ALBUM_YEAR_SPAN).unwrap_or_default()
    }

    fn lists(index: usize, list: &AlbumListType) -> bool {
        match list {
            AlbumListType::ByGenre(genre) => Self::album_genre(index) == genre,
            AlbumListType::ByYear(years) => {
                (years.from()..=years.to()).contains(&Self::album_year(index))
            }
            _ => true,
        }
    }

    pub(super) fn album_requests(&self) -> Vec<AlbumListType> {
        self.album_requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(super) fn search_requests(&self) -> Vec<SearchQuery> {
        self.search_requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(super) fn search_results() -> Result<LibraryItems, SubsonicError> {
        let album = Self::album(0)?;
        Ok(LibraryItems {
            artists: vec![Self::artist_named(0)?],
            tracks: Self::tracks(&album.id)?,
            albums: vec![album],
        })
    }

    pub(super) fn star_on_server(&self, target: StarTarget) {
        self.favorite_changes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((target, Favorite::Starred));
    }

    fn is_starred(&self, target: &StarTarget, initially: Favorite) -> bool {
        if self.favorite_replies == FavoriteReplies::Reject {
            return initially == Favorite::Starred;
        }
        self.favorite_changes()
            .iter()
            .rev()
            .find(|(changed, _)| changed == target)
            .map_or(initially, |(_, favorite)| *favorite)
            == Favorite::Starred
    }

    fn starred_items(&self) -> Result<LibraryItems, SubsonicError> {
        let albums = (0..self.album_count())
            .map(Self::album)
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .filter(|album| self.is_starred(&StarTarget::Album(album.id.clone()), album.favorite))
            .map(|album| Album {
                favorite: Favorite::Starred,
                ..album
            })
            .collect();
        let first_album = Self::album(0)?;
        let tracks = Self::tracks(&first_album.id)?
            .into_iter()
            .filter(|track| self.is_starred(&StarTarget::Track(track.id.clone()), track.favorite))
            .collect();
        Ok(LibraryItems {
            artists: Vec::new(),
            albums,
            tracks,
        })
    }

    fn artist_named(index: usize) -> Result<Artist, SubsonicError> {
        Ok(Artist {
            id: ArtistId::try_from(format!("{ARTIST_ID_PREFIX}{index}"))?,
            name: format!("Artist {index}"),
            album_count: Some(1),
            cover_art: None,
            favorite: Favorite::Unstarred,
        })
    }

    pub(super) fn with_lyrics(lyrics: Lyrics) -> Self {
        Self {
            lyrics: Some(lyrics),
            ..Self::default()
        }
    }

    pub(super) fn lyrics_requests(&self) -> Vec<TrackId> {
        self.lyrics_requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(super) fn with_duets() -> Self {
        Self {
            kind: AlbumKind::Duet,
            ..Self::default()
        }
    }

    fn duet(album: Album) -> Result<Album, SubsonicError> {
        let mut artists = album.artists.artists;
        let lead = artists
            .first()
            .map_or_else(String::new, |artist| artist.name.clone());
        artists.push(CreditedArtist {
            id: Some(ArtistId::try_from(DUET_PARTNER_ID)?),
            name: DUET_PARTNER.to_owned(),
        });
        Ok(Album {
            artists: ArtistCredits::new(Some(format!("{lead} & {DUET_PARTNER}")), artists),
            ..album
        })
    }

    pub(super) fn with_reissues() -> Self {
        Self {
            kind: AlbumKind::Reissue,
            ..Self::default()
        }
    }

    fn reissue(album: Album) -> Album {
        Album {
            metadata: AlbumMetadata {
                disc_titles: REISSUE_DISC_TITLES
                    .iter()
                    .zip(1..)
                    .map(|(title, disc)| DiscTitle {
                        disc,
                        title: (*title).to_owned(),
                    })
                    .collect(),
                release_types: vec![ReleaseType::Album, ReleaseType::Compilation],
                original_release_date: Some(ReleaseDate::Year(REISSUE_ORIGINAL_YEAR)),
                record_labels: vec![REISSUE_LABEL.to_owned()],
                explicit_status: ExplicitStatus::Explicit,
                ..AlbumMetadata::default()
            },
            ..album
        }
    }

    fn reissue_disc(track_number: Option<u32>) -> u32 {
        if track_number.unwrap_or_default() <= FIRST_DISC_TRACKS {
            1
        } else {
            2
        }
    }

    pub(super) fn with_track_covers() -> Self {
        Self {
            track_covers: true,
            ..Self::default()
        }
    }

    pub(super) fn with_long_titles() -> Self {
        Self {
            titles: TrackTitles::Long,
            ..Self::default()
        }
    }

    pub(super) fn track_cover(track: &TrackId) -> Result<CoverArtId, SubsonicError> {
        Ok(CoverArtId::try_from(format!(
            "{TRACK_COVER_PREFIX}{track}"
        ))?)
    }

    pub(super) fn rejecting_favorites() -> Self {
        Self {
            favorite_replies: FavoriteReplies::Reject,
            ..Self::default()
        }
    }

    pub(super) fn rating_changes(&self) -> Vec<(StarTarget, Rating)> {
        self.rating_changes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(super) fn favorite_changes(&self) -> Vec<(StarTarget, Favorite)> {
        self.favorite_changes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(super) fn with_server_queue(queue: SavedQueue) -> Self {
        Self {
            server_queue: Mutex::new(Some(queue)),
            ..Self::default()
        }
    }

    pub(super) fn queue_saves(&self) -> Vec<SavedQueue> {
        self.queue_saves
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(super) fn set_offline(&self, offline: bool) {
        self.offline.store(offline, Ordering::SeqCst);
    }

    pub(super) fn scrobbles(&self) -> Vec<(TrackId, Submission)> {
        self.scrobbles
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(super) fn cover_fetches(&self) -> HashMap<CoverArtId, usize> {
        self.cover_fetches
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(super) fn tracks(album: &AlbumId) -> Result<Vec<Track>, SubsonicError> {
        (0..TRACKS_PER_ALBUM)
            .map(|number| {
                Ok(Track {
                    id: TrackId::try_from(format!("{album}-track-{number}"))?,
                    title: if number == FEATURING_TRACK {
                        format!("Track {number} (Feat. {FEATURED_ARTIST})")
                    } else {
                        format!("Track {number}")
                    },
                    album: None,
                    album_id: Some(album.clone()),
                    artists: ArtistCredits::default(),
                    album_artists: ArtistCredits::default(),
                    contributors: Vec::new(),
                    track_number: u32::try_from(number + 1).ok(),
                    disc_number: None,
                    year: None,
                    genre: None,
                    duration: Some(Duration::from_secs(TRACK_SECONDS)),
                    cover_art: None,
                    rating: Rating::Unrated,
                    favorite: if number == STARRED_TRACK {
                        Favorite::Starred
                    } else {
                        Favorite::Unstarred
                    },
                    replay_gain: ReplayGain::default(),
                    format: TrackFormat::default(),
                    last_played: None,
                    origin: TrackOrigin::Library,
                })
            })
            .collect()
    }

    fn album(index: usize) -> Result<Album, SubsonicError> {
        Ok(Album {
            id: AlbumId::try_from(format!("album-{index}"))?,
            name: format!("Album {index:05}"),
            artists: ArtistCredits::from(CreditedArtist {
                id: Some(ArtistId::try_from(format!("{ARTIST_ID_PREFIX}{index}"))?),
                name: format!("Artist {index}"),
            }),
            year: Some(Self::album_year(index)),
            genres: vec![Self::album_genre(index).to_owned()],
            track_count: None,
            duration: None,
            cover_art: Some(CoverArtId::try_from(format!("cover-{index}"))?),
            rating: Rating::Unrated,
            favorite: if index == STARRED_ALBUM {
                Favorite::Starred
            } else {
                Favorite::Unstarred
            },
            metadata: AlbumMetadata::default(),
            last_played: None,
        })
    }
}

impl Default for FakeLibrary {
    fn default() -> Self {
        Self::with_albums(DEFAULT_ALBUM_COUNT)
    }
}

impl MusicLibrary for FakeLibrary {
    fn albums(&self, list: &AlbumListType, page: Page) -> Result<Vec<Album>, SubsonicError> {
        self.album_requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(list.clone());
        if self.failing_lists.contains(list) {
            return Err(SubsonicError::Request(RequestError::HttpStatus(
                HTTP_SERVER_ERROR,
            )));
        }

        (0..self.album_count())
            .filter(|index| Self::lists(*index, list) && self.extras.holds_album(*index))
            .skip(usize::try_from(page.offset()).unwrap_or(usize::MAX))
            .take(usize::from(page.size()))
            .map(|index| {
                let album = Self::album(index)?;
                Ok(match (index, self.first_album_release) {
                    (0, Some(release)) => Album {
                        metadata: AlbumMetadata {
                            original_release_date: Some(release),
                            ..album.metadata
                        },
                        ..album
                    },
                    _ => album,
                })
            })
            .collect()
    }

    fn similar_songs(
        &self,
        _track: &TrackId,
        _count: SongCount,
    ) -> Result<Vec<Track>, SubsonicError> {
        self.mix()
    }

    fn artist_similar_songs(
        &self,
        _artist: &ArtistId,
        _count: SongCount,
    ) -> Result<Vec<Track>, SubsonicError> {
        self.mix()
    }

    fn artist_info(&self, _artist: &ArtistId) -> Result<ArtistInfo, SubsonicError> {
        if !self.last_fm {
            return Ok(ArtistInfo::default());
        }
        Ok(ArtistInfo {
            biography: Some(ARTIST_BIOGRAPHY.to_owned()),
            similar_artists: vec![Artist {
                id: ArtistId::try_from(format!("{ARTIST_ID_PREFIX}{SIMILAR_ARTIST}"))?,
                name: format!("Artist {SIMILAR_ARTIST}"),
                album_count: Some(1),
                cover_art: None,
                favorite: Favorite::Unstarred,
            }],
            last_fm_url: None,
            music_brainz_id: None,
        })
    }

    fn top_songs(
        &self,
        _artist_name: &str,
        _count: SongCount,
    ) -> Result<Vec<Track>, SubsonicError> {
        self.mix()
    }

    fn random_songs(
        &self,
        _filter: &RandomSongFilter,
        _count: SongCount,
    ) -> Result<Vec<Track>, SubsonicError> {
        self.mix()
    }

    fn music_folders(&self) -> Result<Vec<MusicFolder>, SubsonicError> {
        Ok(self.extras.folders.clone())
    }

    fn set_music_folder(&self, folder: Option<MusicFolderId>) {
        self.extras.choose_folder(folder);
    }

    fn folder_index(&self) -> Result<FolderContents, SubsonicError> {
        self.extras.directory(None)
    }

    fn music_directory(&self, id: &DirectoryId) -> Result<FolderContents, SubsonicError> {
        self.extras.directory(Some(id))
    }

    fn radio_stations(&self) -> Result<Vec<RadioStation>, SubsonicError> {
        self.extras.radio_stations()
    }

    fn podcast_channels(&self) -> Result<Vec<PodcastChannel>, SubsonicError> {
        self.extras.podcast_channels()
    }

    fn podcast_episodes(
        &self,
        id: &PodcastChannelId,
    ) -> Result<Vec<PodcastEpisode>, SubsonicError> {
        self.extras.podcast_episodes(id)
    }

    fn newest_podcast_episodes(&self, count: u16) -> Result<Vec<PodcastEpisode>, SubsonicError> {
        self.extras.newest_podcast_episodes(count)
    }

    fn podcast_episode(&self, id: &PodcastEpisodeId) -> Result<PodcastEpisode, SubsonicError> {
        self.extras.podcast_episode(id)
    }

    fn bookmarks(&self) -> Result<Vec<Bookmark>, SubsonicError> {
        self.extras.bookmarks()
    }

    fn save_bookmark(&self, bookmark: &Bookmark) -> Result<(), SubsonicError> {
        self.extras.save_bookmark(bookmark)
    }

    fn delete_bookmark(&self, track: &TrackId) -> Result<(), SubsonicError> {
        self.extras.delete_bookmark(track)
    }

    fn shares(&self) -> Result<Vec<Share>, SubsonicError> {
        self.extras.shares()
    }

    fn create_share(&self, target: &ShareTarget) -> Result<Option<Share>, SubsonicError> {
        self.extras.create_share(target)
    }

    fn scan_status(&self) -> Result<ScanStatus, SubsonicError> {
        self.extras.scan_status(self.track_count)
    }

    fn start_scan(&self) -> Result<ScanStatus, SubsonicError> {
        self.extras.start_scan()
    }

    fn scan_permission(&self) -> Result<ScanPermission, SubsonicError> {
        Ok(self.extras.scan_permission)
    }

    fn track_count(&self) -> Result<Option<TrackCount>, SubsonicError> {
        self.track_count
            .map(Some)
            .ok_or(SubsonicError::Request(RequestError::HttpStatus(
                HTTP_NOT_FOUND,
            )))
    }

    fn genres(&self) -> Result<Vec<Genre>, SubsonicError> {
        if !self.genres_available {
            return Ok(Vec::new());
        }

        Ok(ALBUM_GENRES
            .iter()
            .map(|name| Genre {
                name: (*name).to_owned(),
                album_count: u32::try_from(
                    (0..self.album_count())
                        .filter(|index| Self::album_genre(*index) == *name)
                        .count(),
                )
                .ok(),
                track_count: None,
            })
            .collect())
    }

    fn album(&self, id: &AlbumId) -> Result<AlbumDetail, SubsonicError> {
        let index = id
            .as_ref()
            .trim_start_matches("album-")
            .parse()
            .unwrap_or_default();

        let mut tracks = Self::tracks(id)?;
        if self.kind == AlbumKind::Reissue {
            for track in &mut tracks {
                track.disc_number = Some(Self::reissue_disc(track.track_number));
            }
        }
        if self.track_covers {
            for track in &mut tracks {
                track.cover_art = Some(Self::track_cover(&track.id)?);
            }
        }
        if self.titles == TrackTitles::Long {
            for track in &mut tracks {
                LONG_TRACK_TITLE.clone_into(&mut track.title);
            }
        }
        let album = Self::album(index)?;
        Ok(AlbumDetail {
            album: match self.kind {
                AlbumKind::Solo => album,
                AlbumKind::Duet => Self::duet(album)?,
                AlbumKind::Reissue => Self::reissue(album),
            },
            tracks,
        })
    }

    fn search(
        &self,
        query: &SearchQuery,
        _pages: SearchPages,
    ) -> Result<LibraryItems, SubsonicError> {
        self.search_requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(query.clone());
        Self::search_results()
    }

    fn starred(&self) -> Result<LibraryItems, SubsonicError> {
        self.starred_items()
    }

    fn create_playlist(
        &self,
        name: &str,
        tracks: &[TrackId],
    ) -> Result<Option<PlaylistDetail>, SubsonicError> {
        let mut playlists = self
            .playlists
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let id = PlaylistId::try_from(format!("playlist-{}", playlists.len()))?;
        let tracks = tracks
            .iter()
            .map(Self::track_by_id)
            .collect::<Result<Vec<_>, _>>()?;
        let detail = PlaylistDetail {
            playlist: Self::playlist_header(id, name.to_owned(), &tracks),
            tracks,
        };
        playlists.push(detail.clone());
        Ok(Some(detail))
    }

    fn update_playlist(
        &self,
        id: &PlaylistId,
        changes: &PlaylistChanges,
    ) -> Result<(), SubsonicError> {
        self.edit_playlist(id, |detail| {
            for index in changes.removal_order() {
                if index < detail.tracks.len() {
                    detail.tracks.remove(index);
                }
            }
            for track in &changes.added {
                detail.tracks.push(Self::track_by_id(track)?);
            }
            Ok(())
        })
    }

    fn replace_playlist_tracks(
        &self,
        id: &PlaylistId,
        tracks: &[TrackId],
    ) -> Result<(), SubsonicError> {
        self.edit_playlist(id, |detail| {
            let replaced = tracks
                .iter()
                .map(|track| {
                    detail
                        .tracks
                        .iter()
                        .find(|existing| existing.id == *track)
                        .cloned()
                        .map_or_else(|| Self::track_by_id(track), Ok)
                })
                .collect::<Result<Vec<_>, _>>()?;
            detail.tracks = replaced;
            Ok(())
        })
    }

    fn delete_playlist(&self, id: &PlaylistId) -> Result<(), SubsonicError> {
        self.playlists
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|detail| detail.playlist.id != *id);
        Ok(())
    }

    fn playlists(&self) -> Result<Vec<Playlist>, SubsonicError> {
        Ok(self
            .stored_playlists()
            .into_iter()
            .map(|detail| detail.playlist)
            .collect())
    }

    fn playlist(&self, id: &PlaylistId) -> Result<PlaylistDetail, SubsonicError> {
        self.stored_playlists()
            .into_iter()
            .find(|detail| detail.playlist.id == *id)
            .ok_or(SubsonicError::Server {
                code: ErrorCode::NotFound,
                message: None,
            })
    }

    fn artists(&self) -> Result<Vec<Artist>, SubsonicError> {
        if self.offline.load(Ordering::SeqCst) {
            return Err(SubsonicError::Request(RequestError::Connection));
        }
        (0..FAKE_ARTISTS).map(Self::artist_named).collect()
    }

    fn artist(&self, id: &ArtistId) -> Result<ArtistDetail, SubsonicError> {
        let index = id
            .as_ref()
            .trim_start_matches(ARTIST_ID_PREFIX)
            .parse::<usize>()
            .unwrap_or(usize::MAX);
        let cover_art = match index {
            ALBUM_WITH_ARTIST_ART => Some(CoverArtId::try_from(format!(
                "{ARTIST_COVER_PREFIX}{index}"
            ))?),
            ALBUM_WITHOUT_ARTIST_ART => None,
            _ => {
                return Err(SubsonicError::Server {
                    code: ErrorCode::NotFound,
                    message: None,
                });
            }
        };
        Ok(ArtistDetail {
            artist: Artist {
                id: id.clone(),
                name: format!("Artist {index}"),
                album_count: None,
                cover_art,
                favorite: Favorite::Unstarred,
            },
            albums: vec![Self::album(index)?],
        })
    }

    fn cover_art(&self, id: &CoverArtId, _size: NonZeroU32) -> Result<Vec<u8>, SubsonicError> {
        let mut fetches = self
            .cover_fetches
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let count = fetches.entry(id.clone()).or_default();
        *count += 1;
        if *count <= self.missing_cover_fetches {
            return Err(SubsonicError::Server {
                code: ErrorCode::NotFound,
                message: None,
            });
        }

        Ok(ONE_PIXEL_PNG.to_vec())
    }

    fn set_favorite(&self, target: &StarTarget, favorite: Favorite) -> Result<(), SubsonicError> {
        self.favorite_changes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((target.clone(), favorite));
        match self.favorite_replies {
            FavoriteReplies::Accept => Ok(()),
            FavoriteReplies::Reject => Err(SubsonicError::Server {
                code: ErrorCode::NotAuthorized,
                message: None,
            }),
        }
    }

    fn set_rating(&self, target: &StarTarget, rating: Rating) -> Result<(), SubsonicError> {
        self.rating_changes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((target.clone(), rating));
        match self.favorite_replies {
            FavoriteReplies::Accept => Ok(()),
            FavoriteReplies::Reject => Err(SubsonicError::Server {
                code: ErrorCode::NotAuthorized,
                message: None,
            }),
        }
    }

    fn lyrics(&self, track: &Track) -> Result<Option<Lyrics>, SubsonicError> {
        self.lyrics_requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(track.id.clone());
        Ok(self.lyrics.clone())
    }

    fn scrobble(&self, track: &TrackId, submission: &Submission) -> Result<(), SubsonicError> {
        if self.offline.load(Ordering::SeqCst) {
            return Err(SubsonicError::Request(RequestError::Connection));
        }
        self.scrobbles
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((track.clone(), *submission));
        Ok(())
    }

    fn play_queue(&self) -> Result<Option<SavedQueue>, SubsonicError> {
        Ok(self
            .server_queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone())
    }

    fn save_play_queue(&self, queue: &SavedQueue) -> Result<(), SubsonicError> {
        self.queue_saves
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(queue.clone());
        *self
            .server_queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(queue.clone());
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct MemoryLyricsIndex {
    kept: Mutex<Vec<(Track, Lyrics)>>,
}

impl MemoryLyricsIndex {
    pub(super) fn kept(&self) -> Vec<TrackId> {
        self.kept
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .map(|(track, _)| track.id.clone())
            .collect()
    }
}

impl LyricsIndex for MemoryLyricsIndex {
    fn keep(&self, track: &Track, lyrics: &Lyrics) -> Result<(), CacheError> {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        kept.retain(|(kept, _)| kept.id != track.id);
        kept.push((track.clone(), lyrics.clone()));
        Ok(())
    }

    fn search(&self, query: &SearchQuery, limit: usize) -> Result<Vec<LyricsMatch>, CacheError> {
        let needle = query.as_ref().to_lowercase();
        let kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(kept
            .iter()
            .filter_map(|(track, lyrics)| {
                let Lyrics::Synced(synced) = lyrics else {
                    return None;
                };
                let hits = synced
                    .lines()
                    .iter()
                    .filter(|line| line.text.to_lowercase().contains(&needle))
                    .collect::<Vec<_>>();
                let first = hits.first()?.start;
                Some(LyricsMatch {
                    track: track.clone(),
                    lines: hits.len(),
                    first: Some(first),
                })
            })
            .take(limit)
            .collect())
    }
}

#[derive(Default)]
pub(super) struct MemoryBacklog {
    next_id: AtomicI64,
    plays: Mutex<Vec<PendingScrobble>>,
}

impl MemoryBacklog {
    pub(super) fn plays(&self) -> Vec<PendingScrobble> {
        self.plays
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl ScrobbleBacklog for MemoryBacklog {
    fn keep(&self, track: &TrackId, started_at: SystemTime) -> Result<(), CacheError> {
        let id = PendingScrobbleId::from(self.next_id.fetch_add(1, Ordering::SeqCst));
        self.plays
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(PendingScrobble {
                id,
                track: track.clone(),
                started_at,
            });
        Ok(())
    }

    fn pending(&self) -> Result<Vec<PendingScrobble>, CacheError> {
        Ok(self.plays())
    }

    fn remove(&self, id: PendingScrobbleId) -> Result<(), CacheError> {
        self.plays
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|play| play.id != id);
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct FakePlayer {
    commands: Mutex<Vec<Command>>,
}

impl FakePlayer {
    pub(super) fn commands(&self) -> Vec<Command> {
        self.commands
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

pub(super) const OUTPUT_DEVICES: [(&str, &str, OutputKind, OutputConnection); 2] = [
    (
        "fake:speakers",
        "Desk speakers",
        OutputKind::Speakers,
        OutputConnection::Usb,
    ),
    (
        "fake:headphones",
        "Studio headphones",
        OutputKind::Headphones,
        OutputConnection::Bluetooth,
    ),
];

pub(super) fn output_device(index: usize) -> Option<OutputDevice> {
    let (id, name, kind, connection) = OUTPUT_DEVICES.get(index)?;
    Some(OutputDevice {
        id: OutputDeviceId::try_from(*id).ok()?,
        name: (*name).to_owned(),
        kind: *kind,
        connection: *connection,
    })
}

impl PlaybackControl for FakePlayer {
    fn send(&self, command: Command) -> Result<(), EngineError> {
        self.commands
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(command);
        Ok(())
    }

    fn output_devices(&self) -> Result<OutputDevices, OutputError> {
        Ok(OutputDevices {
            devices: (0..OUTPUT_DEVICES.len())
                .filter_map(output_device)
                .collect(),
            default: output_device(0).map(|device| device.id),
        })
    }
}

#[derive(Default)]
pub(super) struct MemoryPlaylistCovers {
    saved: Mutex<HashMap<PlaylistId, Vec<u8>>>,
}

impl MemoryPlaylistCovers {
    pub(super) fn saved(&self, playlist: &PlaylistId) -> Option<Vec<u8>> {
        self.saved
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(playlist)
            .cloned()
    }
}

impl PlaylistCovers for MemoryPlaylistCovers {
    fn load(&self, playlist: &PlaylistId) -> Result<Option<Vec<u8>>, CacheError> {
        Ok(self.saved(playlist))
    }

    fn save(&self, playlist: &PlaylistId, image: &[u8]) -> Result<(), CacheError> {
        self.saved
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(playlist.clone(), image.to_vec());
        Ok(())
    }

    fn remove(&self, playlist: &PlaylistId) -> Result<(), CacheError> {
        self.saved
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(playlist);
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct FakeConnector {
    attempts: Mutex<Vec<ServerUrl>>,
    pub(super) library: Arc<FakeLibrary>,
    pub(super) player: Arc<FakePlayer>,
    pub(super) backlog: Arc<MemoryBacklog>,
    pub(super) lyrics: Arc<MemoryLyricsIndex>,
    pub(super) playlist_covers: Arc<MemoryPlaylistCovers>,
    engine_events: Mutex<Option<Sender<PlaybackEvent>>>,
    forgotten: Mutex<Vec<Server>>,
}

impl FakeConnector {
    pub(super) fn with_library(library: FakeLibrary) -> Self {
        Self {
            attempts: Mutex::default(),
            library: Arc::new(library),
            player: Arc::default(),
            backlog: Arc::default(),
            lyrics: Arc::default(),
            playlist_covers: Arc::default(),
            engine_events: Mutex::default(),
            forgotten: Mutex::default(),
        }
    }

    pub(super) fn forgotten(&self) -> Vec<Server> {
        self.forgotten
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(super) fn emit(&self, event: PlaybackEvent) {
        let sent = self
            .engine_events
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .map(|events| events.send(event));
        assert!(matches!(sent, Some(Ok(()))), "the player bar is listening");
    }

    fn session(&self, server: Server) -> Session {
        self.library.set_music_folder(server.music_folder.clone());
        let (sender, events) = mpsc::channel();
        *self
            .engine_events
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(sender);
        Session {
            server,
            library: Arc::clone(&self.library) as Arc<dyn MusicLibrary>,
            playback: Some(Playback {
                control: Arc::clone(&self.player) as Arc<dyn PlaybackControl>,
                events,
            }),
            backlog: Arc::clone(&self.backlog) as Arc<dyn ScrobbleBacklog>,
            lyrics: Arc::clone(&self.lyrics) as Arc<dyn LyricsIndex>,
            playlist_covers: Arc::clone(&self.playlist_covers) as Arc<dyn PlaylistCovers>,
        }
    }

    pub(super) fn attempts(&self) -> Vec<ServerUrl> {
        self.attempts
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl ServerConnector for FakeConnector {
    fn connect(&self, url: ServerUrl, credentials: Credentials) -> Result<Session, ConnectError> {
        self.attempts
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(url.clone());

        if url.as_str() != VALID_URL {
            return Err(ConnectError::Unreachable);
        }
        let credential_kind = CredentialKind::from(&credentials);
        let username = match credentials {
            Credentials::Password { username, password } if password.expose() == PASSWORD => {
                username
            }
            Credentials::Password { .. } => return Err(ConnectError::WrongCredentials),
            Credentials::ApiKey(key) if key.expose() == API_KEY => USERNAME.to_owned(),
            Credentials::ApiKey(_) => return Err(ConnectError::InvalidApiKey),
        };

        Ok(self.session(Server {
            id: ServerId::try_from(SERVER_ID).map_err(|_| ConnectError::NotSaved)?,
            url,
            username,
            credential_kind,
            music_folder: None,
        }))
    }

    fn resume(&self, server: Server) -> Result<Session, ConnectError> {
        if server.url.as_str() != VALID_URL {
            return Err(ConnectError::Unreachable);
        }

        Ok(self.session(server))
    }

    fn forget(&self, server: &Server) -> Result<(), CacheError> {
        self.forgotten
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(server.clone());
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct MemorySettings {
    saved: Mutex<Option<Settings>>,
    output_device: Mutex<Option<OutputDeviceId>>,
    music_folders: Mutex<Vec<(ServerId, Option<MusicFolderId>)>>,
}

impl MemorySettings {
    pub(super) fn saved(&self) -> Option<Settings> {
        *self.saved.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn saved_output_device(&self) -> Option<OutputDeviceId> {
        self.output_device
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(super) fn saved_music_folders(&self) -> Vec<(ServerId, Option<MusicFolderId>)> {
        self.music_folders
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(super) fn startup(&self, saved_server: Option<Server>) -> Startup {
        Startup {
            saved_server,
            settings: self.saved().unwrap_or(Settings {
                start_view: StartView::Albums,
                ..Settings::default()
            }),
            output_device: self.saved_output_device(),
        }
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

pub(super) fn saved_server() -> Result<Server, Box<dyn Error>> {
    Ok(Server {
        id: ServerId::try_from(SERVER_ID)?,
        url: ServerUrl::try_from(VALID_URL)?,
        username: USERNAME.to_owned(),
        credential_kind: CredentialKind::Password,
        music_folder: None,
    })
}

pub(super) fn open_shell(
    cx: &mut TestAppContext,
    connector: Arc<FakeConnector>,
    saved_server: Option<Server>,
) -> gpui_kit::Result<(AnyWindowHandle, Entity<AppShell>)> {
    open_shell_with(cx, connector, &Arc::default(), saved_server)
}

pub(super) fn open_shell_with(
    cx: &mut TestAppContext,
    connector: Arc<FakeConnector>,
    settings: &Arc<MemorySettings>,
    saved_server: Option<Server>,
) -> gpui_kit::Result<(AnyWindowHandle, Entity<AppShell>)> {
    let (media, _probe) = fake_media();
    open_shell_with_media(cx, connector, settings, saved_server, media)
}

pub(super) fn open_shell_with_media(
    cx: &mut TestAppContext,
    connector: Arc<FakeConnector>,
    settings: &Arc<MemorySettings>,
    saved_server: Option<Server>,
    media: SystemMedia,
) -> gpui_kit::Result<(AnyWindowHandle, Entity<AppShell>)> {
    open_shell_with_updater(cx, connector, settings, saved_server, media, None)
}

pub(super) fn open_shell_with_updater(
    cx: &mut TestAppContext,
    connector: Arc<FakeConnector>,
    settings: &Arc<MemorySettings>,
    saved_server: Option<Server>,
    media: SystemMedia,
    updater: Option<Arc<dyn Updater>>,
) -> gpui_kit::Result<(AnyWindowHandle, Entity<AppShell>)> {
    cx.update(|cx| {
        gpui_kit::init(cx);
        bind_keys(cx)
    })?;
    let startup = settings.startup(saved_server);
    let store = Arc::clone(settings) as Arc<dyn SettingsStore>;
    let opened = cx.update(|cx| {
        gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| AppShell::new(connector, store, startup, media, updater, window, cx))
        })
    })?;
    set_window_active(cx, opened.0, true);
    Ok(opened)
}

pub(super) struct OpenedAlbum {
    pub(super) window: AnyWindowHandle,
    pub(super) shell: Entity<AppShell>,
    pub(super) connector: Arc<FakeConnector>,
}

impl OpenedAlbum {
    pub(super) fn album_page(&self, cx: &TestAppContext) -> Option<Entity<AlbumPage>> {
        cx.read(|cx| match &self.shell.read(cx).screen {
            Screen::Library {
                content: LibraryContent::Ready(browser),
                ..
            } => browser.album.as_ref().map(|(page, _)| page.clone()),
            Screen::Library { .. } | Screen::Connect(_) => None,
        })
    }
}

pub(super) fn open_first_album(cx: &mut TestAppContext) -> Option<OpenedAlbum> {
    open_first_album_from(cx, Arc::new(FakeConnector::default()))
}

pub(super) fn open_first_album_from(
    cx: &mut TestAppContext,
    connector: Arc<FakeConnector>,
) -> Option<OpenedAlbum> {
    open_first_album_with(cx, connector, &Arc::default())
}

pub(super) fn open_first_album_with(
    cx: &mut TestAppContext,
    connector: Arc<FakeConnector>,
    settings: &Arc<MemorySettings>,
) -> Option<OpenedAlbum> {
    let server = saved_server().ok()?;
    let (window, shell) =
        open_shell_with(cx, Arc::clone(&connector), settings, Some(server)).ok()?;
    cx.run_until_parked();
    click(cx, window, card_id(0))?;

    Some(OpenedAlbum {
        window,
        shell,
        connector,
    })
}

const FRAME: Duration = Duration::from_micros(16_667);
const FRAMES_IN_A_SECOND: usize = 60;

#[derive(Default)]
pub(super) struct Redraws {
    notified: Rc<Cell<bool>>,
    watches: Vec<Subscription>,
}

impl Redraws {
    pub(super) fn watch<T: 'static>(mut self, entity: &Entity<T>, cx: &mut TestAppContext) -> Self {
        let notified = Rc::clone(&self.notified);
        let watch = cx.update(|cx| cx.observe(entity, move |_, _| notified.set(true)));
        self.watches.push(watch);
        self
    }

    pub(super) fn in_a_second(&self, cx: &mut TestAppContext, window: AnyWindowHandle) -> usize {
        (0..FRAMES_IN_A_SECOND)
            .filter(|_| {
                self.notified.set(false);
                cx.executor().advance_clock(FRAME);
                cx.run_until_parked();
                let frame = cx.update_window(window, |_, window, cx| {
                    window.simulate_next_frame(cx);
                    window.render_frame(cx);
                });
                frame.is_ok() && self.notified.get()
            })
            .count()
    }
}

pub(super) fn set_window_active(cx: &mut TestAppContext, window: AnyWindowHandle, active: bool) {
    if active {
        let activated = cx.update_window(window, |_, window, _| window.activate_window());
        assert!(activated.is_ok(), "the window is open");
        cx.run_until_parked();
    } else {
        VisualTestContext::from_window(window, cx).deactivate_window();
    }
}

pub(super) fn bounds_of(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    id: impl Into<ElementId>,
) -> Option<Bounds<Pixels>> {
    let id = id.into();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.try_find(id).map(|element| element.bounds())
    })
    .ok()
    .flatten()
}

pub(super) fn top_of(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    id: impl Into<ElementId>,
) -> Option<Pixels> {
    bounds_of(cx, window, id).map(|bounds| bounds.top())
}

pub(super) fn click(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    id: impl Into<ElementId>,
) -> Option<()> {
    let id = id.into();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(id, cx);
    })
    .ok()?;
    cx.run_until_parked();
    Some(())
}

#[derive(Clone, Default)]
pub(super) struct PublishedMedia(Arc<Mutex<Vec<Option<NowPlaying>>>>);

impl PublishedMedia {
    pub(super) fn updates(&self) -> Vec<Option<NowPlaying>> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn record(&self, update: Option<NowPlaying>) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(update);
    }
}

struct FakeMediaSession(PublishedMedia);

impl MediaSessionPort for FakeMediaSession {
    fn publish(&mut self, now: &NowPlaying) {
        self.0.record(Some(now.clone()));
    }

    fn clear(&mut self) {
        self.0.record(None);
    }
}

pub(super) struct MediaProbe {
    pub(super) published: PublishedMedia,
    pub(super) requests: RequestSender,
    pub(super) artwork: Arc<CoverArtStore>,
    covers_directory: PathBuf,
}

impl Drop for MediaProbe {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.covers_directory);
    }
}

pub(super) fn fake_media() -> (SystemMedia, MediaProbe) {
    static COUNTER: AtomicU64 = AtomicU64::new(0);

    let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
    let covers_directory = std::env::temp_dir().join(format!(
        "{COVERS_DIRECTORY_PREFIX}-{}-{unique}",
        std::process::id()
    ));
    let artwork = Arc::new(CoverArtStore::new(covers_directory.clone()));
    let published = PublishedMedia::default();
    let (requests, receiver) = request_channel();
    let media = SystemMedia {
        session: Box::new(FakeMediaSession(published.clone())),
        requests: receiver,
        artwork: Arc::clone(&artwork),
    };
    let probe = MediaProbe {
        published,
        requests,
        artwork,
        covers_directory,
    };
    (media, probe)
}
