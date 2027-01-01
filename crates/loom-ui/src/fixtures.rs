mod connector;
mod extras;
mod library;
mod media;
mod player;
mod settings;
mod stores;

pub use connector::{
    API_KEY, FakeConnector, PASSWORD, SERVER_ID, UNREACHABLE_URL, USERNAME, VALID_URL,
    WRONG_API_KEY, WRONG_PASSWORD, empty_copy,
};
pub use extras::{
    ALBUM_DIRECTORY, ARTIST_DIRECTORY, AUDIOBOOKS_FOLDER, FakeExtras, LOOSE_TRACKS, PLS_STATION,
    PLS_STATION_URL, PODCAST_CHANNEL, Refused, SCAN_POLLS, SCANNED_PER_POLL, share_url,
};
pub use library::{
    ALBUM_GENRES, ALBUM_WITH_ARTIST_ART, ALBUM_WITH_MISSING_ARTIST, ALBUM_WITHOUT_ARTIST_ART,
    ARTIST_BIOGRAPHY, DUET_PARTNER, DUET_PARTNER_ID, FAKE_ARTISTS, FEATURED_ARTIST,
    FEATURING_TRACK, FIRST_ALBUM_TITLE, FakeLibrary, FavoriteReplies, LIBRARY_TRACKS,
    LONG_PLAYLIST, LONG_PLAYLIST_TRACKS, LONG_TRACK_TITLE, MIX_ARTIST_PREFIX, MIX_SONGS,
    REISSUE_DISC_TITLES, REISSUE_LABEL, REISSUE_ORIGINAL_YEAR, SIMILAR_ARTIST, SONG_LENGTH,
    STARRED_ALBUM, STARRED_TRACK, SongAnswer, TRACKS_PER_ALBUM, songs_by,
};
pub use media::{MediaProbe, PublishedMedia, TemporaryCovers, fake_media};
pub use player::{FakePlayer, OUTPUT_DEVICES, output_device};
pub use settings::{MemorySettings, saved_server};
pub use stores::{
    MemoryBacklog, MemoryHistory, MemoryLyricsIndex, MemoryPlaylistCovers, MemoryPlaylistSorts,
};

pub mod captures;
