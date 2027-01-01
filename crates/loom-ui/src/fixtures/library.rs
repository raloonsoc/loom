mod catalog;
mod covers;
mod playlists;
mod service;
mod songs;

use super::extras::FakeExtras;
use super::extras::Refused;
use loom_domain::{
    Bookmark, CoverArtId, CreditedArtist, Favorite, Lyrics, PlaylistDetail, Rating, ReleaseDate,
    SavedQueue, ScanPermission, SearchQuery, Submission, Track, TrackCount, TrackId,
};
use loom_subsonic::{AlbumListType, ErrorCode, Page, RequestError, StarTarget, SubsonicError};
use std::collections::{HashMap, HashSet};
use std::num::{NonZeroU32, NonZeroU64};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::Duration;

pub use songs::{SONG_LENGTH, SongAnswer, songs_by};

const DEFAULT_ALBUM_COUNT: usize = 3;
pub const LIBRARY_TRACKS: u64 = 12_482;
pub const DUET_PARTNER: &str = "Duet Partner";
pub const REISSUE_DISC_TITLES: [&str; 2] = ["The Album", "Demos"];
pub const REISSUE_ORIGINAL_YEAR: u16 = 1950;
pub const REISSUE_LABEL: &str = "Reprise";
const FIRST_DISC_TRACKS: u32 = 3;
pub const DUET_PARTNER_ID: &str = "artist-duet-partner";
pub const ALBUM_GENRES: [&str; 3] = ["Folk", "Jazz", "Rock"];
const FIRST_ALBUM_YEAR: u16 = 1960;
const ALBUM_YEAR_SPAN: usize = 50;
pub const MIX_SONGS: usize = 4;
pub const MIX_ARTIST_PREFIX: &str = "Mix Artist ";
const MIX_TRACK_PREFIX: &str = "mix-track-";
pub const ARTIST_BIOGRAPHY: &str = "A songwriter from the prairies.";
pub const SIMILAR_ARTIST: usize = 1;
pub const FAKE_ARTISTS: usize = 12;
pub const TRACKS_PER_ALBUM: usize = 5;
const TRACKS_PER_LONG_ALBUM: usize = 40;
const ALBUMS_PER_ARTIST: usize = 1;
const ALBUMS_PER_PROLIFIC_ARTIST: usize = 24;
pub const FIRST_ALBUM_TITLE: &str = "Album 00000";
pub const FEATURING_TRACK: usize = 1;
pub const FEATURED_ARTIST: &str = "Guest";
pub const LONG_TRACK_TITLE: &str =
    "A Remarkably Long Song Title That Never Fits The Player Bar Or A Narrow Now Playing Column";
pub const STARRED_TRACK: usize = 3;
pub const ALBUM_WITH_ARTIST_ART: usize = 0;
pub const ALBUM_WITHOUT_ARTIST_ART: usize = 1;
pub const ALBUM_WITH_MISSING_ARTIST: usize = 2;
pub const STARRED_ALBUM: usize = 1;
pub const LONG_PLAYLIST: usize = 0;
pub const LONG_PLAYLIST_TRACKS: usize = 300;
const SHORT_PLAYLIST_TRACKS: usize = 3;
const PLAYLIST_OWNER: &str = "alice";
const ARTIST_ID_PREFIX: &str = "artist-";
const ARTIST_COVER_PREFIX: &str = "artist-cover-";
const TRACK_SECONDS: u64 = 180;
const TRACK_COVER_PREFIX: &str = "track-cover-";
const ONE_PIXEL_PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0xB8, 0x60, 0x60, 0xF0,
    0x1F, 0x00, 0x05, 0x34, 0x02, 0x30, 0x85, 0xE7, 0x51, 0xA2, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45,
    0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FavoriteReplies {
    #[default]
    Accept,
    Reject,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum SongLists {
    #[default]
    Chosen,
    EveryAlbum,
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

#[derive(Clone, Copy)]
enum CoverArtwork {
    Solid,
    Illustrated,
    FullSize,
}

#[must_use]
pub struct FakeLibrary {
    album_count: AtomicUsize,
    cover_fetches: Mutex<HashMap<CoverArtId, usize>>,
    cover_sizes: Mutex<HashSet<(CoverArtId, NonZeroU32)>>,
    missing_cover_fetches: usize,
    refused_cover: Option<&'static str>,
    favorite_replies: FavoriteReplies,
    favorite_changes: Mutex<Vec<(StarTarget, Favorite)>>,
    rating_changes: Mutex<Vec<(StarTarget, Rating)>>,
    tracks_per_album: usize,
    songs_listed: SongLists,
    refusing_albums: AtomicBool,
    albums_per_artist: usize,
    track_covers: bool,
    cover_artwork: CoverArtwork,
    titles: TrackTitles,
    kind: AlbumKind,
    lyrics: Option<Lyrics>,
    lyrics_requests: Mutex<Vec<TrackId>>,
    search_requests: Mutex<Vec<SearchQuery>>,
    album_requests: Mutex<Vec<AlbumListType>>,
    album_orders: Vec<(AlbumListType, Vec<usize>)>,
    failing_lists: Vec<AlbumListType>,
    fail_albums_after: Option<usize>,
    first_album_release: Option<ReleaseDate>,
    genres_available: bool,
    track_count: Option<TrackCount>,
    last_fm: bool,
    top_song_artists: Option<Vec<CreditedArtist>>,
    playlists: Mutex<Vec<PlaylistDetail>>,
    rejecting_playlist_edits: AtomicBool,
    scrobbles: Mutex<Vec<(TrackId, Submission)>>,
    song_catalog: Vec<Track>,
    song_requests: Mutex<Vec<Page>>,
    song_answer: Mutex<SongAnswer>,
    song_page_limit: Option<usize>,
    song_lookups: Mutex<Vec<TrackId>>,
    offline: AtomicBool,
    unreachable: AtomicBool,
    answer_time: Duration,
    signed_out: AtomicBool,
    server_queue: Mutex<Option<SavedQueue>>,
    queue_saves: Mutex<Vec<SavedQueue>>,
    pub extras: FakeExtras,
}

impl FakeLibrary {
    pub fn with_capture_covers(mut self) -> Self {
        self.cover_artwork = CoverArtwork::Illustrated;
        self.track_covers = true;
        self
    }

    pub fn with_tracks_per_album(mut self, tracks: usize) -> Self {
        self.tracks_per_album = tracks;
        self
    }

    pub fn with_long_pages(self) -> Self {
        Self {
            tracks_per_album: TRACKS_PER_LONG_ALBUM,
            albums_per_artist: ALBUMS_PER_PROLIFIC_ARTIST,
            ..self
        }
    }

    pub fn without_cover(mut self, cover: &'static str) -> Self {
        self.refused_cover = Some(cover);
        self
    }

    pub fn with_albums_per_artist(mut self, albums: usize) -> Self {
        self.albums_per_artist = albums;
        self
    }

    pub fn with_answer_time(mut self, answer_time: Duration) -> Self {
        self.answer_time = answer_time;
        self
    }

    pub fn with_full_size_covers(mut self) -> Self {
        self.cover_artwork = CoverArtwork::FullSize;
        self.track_covers = true;
        self.with_playlist_covers()
    }

    pub fn with_song_lyrics(mut self, lyrics: Lyrics) -> Self {
        self.lyrics = Some(lyrics);
        self
    }

    pub fn with_album_orders(mut self, orders: Vec<(AlbumListType, Vec<usize>)>) -> Self {
        self.album_orders = orders;
        self
    }

    pub fn with_albums(album_count: usize) -> Self {
        Self {
            album_count: AtomicUsize::new(album_count),
            cover_fetches: Mutex::new(HashMap::new()),
            cover_sizes: Mutex::default(),
            missing_cover_fetches: 0,
            refused_cover: None,
            favorite_replies: FavoriteReplies::Accept,
            favorite_changes: Mutex::default(),
            rating_changes: Mutex::default(),
            tracks_per_album: TRACKS_PER_ALBUM,
            albums_per_artist: ALBUMS_PER_ARTIST,
            track_covers: false,
            cover_artwork: CoverArtwork::Solid,
            titles: TrackTitles::Numbered,
            kind: AlbumKind::Solo,
            lyrics: None,
            lyrics_requests: Mutex::default(),
            search_requests: Mutex::default(),
            album_requests: Mutex::default(),
            album_orders: Vec::new(),
            failing_lists: Vec::new(),
            fail_albums_after: None,
            first_album_release: None,
            genres_available: true,
            track_count: NonZeroU64::new(LIBRARY_TRACKS).map(TrackCount),
            last_fm: true,
            top_song_artists: None,
            playlists: Mutex::new(Self::initial_playlists().unwrap_or_default()),
            rejecting_playlist_edits: AtomicBool::new(false),
            scrobbles: Mutex::default(),
            songs_listed: SongLists::default(),
            refusing_albums: AtomicBool::new(false),
            song_catalog: Vec::new(),
            song_requests: Mutex::default(),
            song_answer: Mutex::default(),
            song_page_limit: None,
            song_lookups: Mutex::default(),
            offline: AtomicBool::new(false),
            unreachable: AtomicBool::new(false),
            answer_time: Duration::ZERO,
            signed_out: AtomicBool::new(false),
            server_queue: Mutex::default(),
            queue_saves: Mutex::default(),
            extras: FakeExtras::default(),
        }
    }

    pub fn without_folder_browsing() -> Self {
        let mut library = Self::default();
        library.extras.refused.push(Refused::FolderBrowsing);
        library
    }

    pub fn with_bookmark(bookmark: Bookmark) -> Self {
        let library = Self::default();
        library.extras.keep_bookmark(bookmark);
        library
    }

    pub fn without_bookmarks() -> Self {
        let mut library = Self::default();
        library.extras.refused.push(Refused::Bookmarks);
        library
    }

    pub fn for_a_listener() -> Self {
        let mut library = Self::default();
        library.extras.scan_permission = ScanPermission::Denied;
        library
    }

    pub fn without_sharing() -> Self {
        let mut library = Self::default();
        library.extras.refused.push(Refused::Sharing);
        library
    }

    pub fn without_podcasts() -> Self {
        let mut library = Self::default();
        library.extras.refused.push(Refused::Podcasts);
        library
    }

    pub fn without_radio() -> Self {
        let mut library = Self::default();
        library.extras.refused.push(Refused::Radio);
        library
    }

    pub fn with_music_folders() -> Self {
        Self {
            extras: FakeExtras::with_folders().unwrap_or_default(),
            ..Self::default()
        }
    }

    pub(super) fn wait_for_the_answer(&self) {
        if !self.answer_time.is_zero() {
            thread::sleep(self.answer_time);
        }
    }

    fn album_count(&self) -> usize {
        self.album_count.load(Ordering::SeqCst)
    }

    pub fn add_album(&self) {
        self.album_count.fetch_add(1, Ordering::SeqCst);
    }

    pub fn stored_playlists(&self) -> Vec<PlaylistDetail> {
        self.playlists
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn without_genres() -> Self {
        Self {
            genres_available: false,
            ..Self::default()
        }
    }

    pub fn without_scan_status() -> Self {
        Self {
            track_count: None,
            ..Self::default()
        }
    }

    pub fn covers_missing_for(fetches: usize) -> Self {
        Self {
            missing_cover_fetches: fetches,
            ..Self::with_albums(1)
        }
    }

    pub fn failing_lists(lists: Vec<AlbumListType>) -> Self {
        Self {
            failing_lists: lists,
            ..Self::default()
        }
    }

    pub fn fail_albums_after(mut self, fetches: usize) -> Self {
        self.fail_albums_after = Some(fetches);
        self
    }

    pub fn first_album_released(release: ReleaseDate) -> Self {
        Self {
            first_album_release: Some(release),
            ..Self::default()
        }
    }

    pub fn without_last_fm() -> Self {
        Self {
            last_fm: false,
            ..Self::default()
        }
    }

    pub fn with_top_song_artists(artists: Vec<CreditedArtist>) -> Self {
        Self {
            top_song_artists: Some(artists),
            ..Self::default()
        }
    }

    pub fn with_lyrics(lyrics: Lyrics) -> Self {
        Self {
            lyrics: Some(lyrics),
            ..Self::default()
        }
    }

    pub fn lyrics_requests(&self) -> Vec<TrackId> {
        self.lyrics_requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn with_duets() -> Self {
        Self {
            kind: AlbumKind::Duet,
            ..Self::default()
        }
    }

    pub fn with_reissues() -> Self {
        Self {
            kind: AlbumKind::Reissue,
            ..Self::default()
        }
    }

    pub fn with_track_covers() -> Self {
        Self {
            track_covers: true,
            ..Self::default()
        }
    }

    pub fn with_long_titles() -> Self {
        Self {
            titles: TrackTitles::Long,
            ..Self::default()
        }
    }

    pub fn rejecting_favorites() -> Self {
        Self {
            favorite_replies: FavoriteReplies::Reject,
            ..Self::default()
        }
    }

    pub fn rejecting_playlist_edits(mut self) -> Self {
        self.rejecting_playlist_edits = AtomicBool::new(true);
        self
    }

    pub fn rating_changes(&self) -> Vec<(StarTarget, Rating)> {
        self.rating_changes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn favorite_changes(&self) -> Vec<(StarTarget, Favorite)> {
        self.favorite_changes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn with_server_queue(queue: SavedQueue) -> Self {
        Self {
            server_queue: Mutex::new(Some(queue)),
            ..Self::default()
        }
    }

    pub fn queue_saves(&self) -> Vec<SavedQueue> {
        self.queue_saves
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn set_offline(&self, offline: bool) {
        self.offline.store(offline, Ordering::SeqCst);
    }

    pub fn refuse_albums(&self, refused: bool) {
        self.refusing_albums.store(refused, Ordering::SeqCst);
    }

    pub fn set_unreachable(&self, unreachable: bool) {
        self.unreachable.store(unreachable, Ordering::SeqCst);
    }

    pub fn reject_the_password(&self) {
        self.signed_out.store(true, Ordering::SeqCst);
    }

    pub(super) fn answers(&self) -> Result<(), SubsonicError> {
        if self.unreachable.load(Ordering::SeqCst) {
            return Err(SubsonicError::Request(RequestError::Connection));
        }
        if self.signed_out.load(Ordering::SeqCst) {
            return Err(SubsonicError::Server {
                code: ErrorCode::WrongCredentials,
                message: None,
            });
        }
        Ok(())
    }

    pub fn scrobbles(&self) -> Vec<(TrackId, Submission)> {
        self.scrobbles
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn cover_sizes(&self) -> HashSet<(CoverArtId, NonZeroU32)> {
        self.cover_sizes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn cover_fetches(&self) -> HashMap<CoverArtId, usize> {
        self.cover_fetches
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl Default for FakeLibrary {
    fn default() -> Self {
        Self::with_albums(DEFAULT_ALBUM_COUNT)
    }
}
