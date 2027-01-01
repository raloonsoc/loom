use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use jiff::civil::Date;

use crate::home_shelf::HomeShelf;
use crate::id::{AlbumId, ArtistId, PlaylistId};
use crate::library::{Album, AlbumDetail, Artist, ArtistDetail, ArtistInfo, Track};
use crate::playlist::Playlist;
use crate::server_feature::ServerFeature;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dated<T> {
    pub day: Date,
    pub value: T,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LibraryCopy {
    pub albums: Option<Vec<Album>>,
    pub artists: Option<Vec<Artist>>,
    pub playlists: Option<Vec<Playlist>>,
    pub shelves: HashMap<HomeShelf, Dated<Vec<Album>>>,
    pub featured: Option<Dated<Album>>,
    pub offered: HashSet<ServerFeature>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlbumCopy {
    pub album: Album,
    pub tracks: Vec<Arc<Track>>,
}

impl From<&AlbumDetail> for AlbumCopy {
    fn from(detail: &AlbumDetail) -> Self {
        Self {
            album: detail.album.clone(),
            tracks: detail.tracks.iter().cloned().map(Arc::new).collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ArtistCopy {
    pub detail: Option<ArtistDetail>,
    pub info: Option<ArtistInfo>,
    pub top_songs: Option<Vec<Arc<Track>>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SongsCopy {
    pub catalog: Option<Vec<Arc<Track>>>,
    pub albums: HashMap<AlbumId, AlbumCopy>,
    pub artists: HashMap<ArtistId, ArtistCopy>,
    pub playlists: HashMap<PlaylistId, Vec<Arc<Track>>>,
}
