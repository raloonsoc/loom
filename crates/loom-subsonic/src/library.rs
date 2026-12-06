mod album;
mod album_list;
mod artists;
mod lyrics;

pub(crate) use album::AlbumDetailPayload;
pub(crate) use album_list::{AlbumHeader, AlbumListPayload};
pub(crate) use artists::{ArtistDetailPayload, ArtistsPayload};
pub(crate) use lyrics::{ClassicLyricsPayload, LyricsListPayload};

use loom_domain::Favorite;
use serde::de::IgnoredAny;

fn favorite(starred: Option<&IgnoredAny>) -> Favorite {
    match starred {
        Some(_) => Favorite::Starred,
        None => Favorite::Unstarred,
    }
}
