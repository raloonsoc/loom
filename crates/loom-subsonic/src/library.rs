mod album;
mod album_list;
mod artist_info;
mod artists;
mod genres;
mod lyrics;
mod play_queue;
mod playlists;
mod search;
mod song_lists;
mod starred;

pub(crate) use album::{AlbumDetailPayload, SongPayload};
pub(crate) use album_list::{AlbumHeader, AlbumListPayload};
pub(crate) use artist_info::ArtistInfoPayload;
pub(crate) use artists::{ArtistDetailPayload, ArtistPayload, ArtistsPayload};
pub(crate) use genres::GenresPayload;
pub(crate) use lyrics::{ClassicLyricsPayload, LyricsListPayload};
pub(crate) use play_queue::{PlayQueueByIndexPayload, PlayQueuePayload};
pub(crate) use playlists::{CreatedPlaylistPayload, PlaylistDetailPayload, PlaylistsPayload};
pub(crate) use search::SearchPayload;
pub(crate) use song_lists::{
    ArtistSimilarSongsPayload, RandomSongsPayload, SimilarSongsPayload, TopSongsPayload,
};
pub(crate) use starred::StarredPayload;

use loom_domain::{Favorite, Rating};
use serde::de::IgnoredAny;

fn favorite(starred: Option<&IgnoredAny>) -> Favorite {
    match starred {
        Some(_) => Favorite::Starred,
        None => Favorite::Unstarred,
    }
}

fn rating(stars: Option<u8>) -> Rating {
    let Some(stars) = stars else {
        return Rating::Unrated;
    };
    Rating::try_from(stars).unwrap_or_else(|error| {
        tracing::warn!(%error, "ignoring an invalid rating from the server");
        Rating::Unrated
    })
}
