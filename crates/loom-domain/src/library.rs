use std::time::Duration;

use crate::id::{AlbumId, ArtistId, CoverArtId, TrackId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Artist {
    pub id: ArtistId,
    pub name: String,
    pub album_count: Option<u32>,
    pub cover_art: Option<CoverArtId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Album {
    pub id: AlbumId,
    pub name: String,
    pub artist: Option<String>,
    pub artist_id: Option<ArtistId>,
    pub year: Option<u16>,
    pub genre: Option<String>,
    pub track_count: Option<u32>,
    pub duration: Option<Duration>,
    pub cover_art: Option<CoverArtId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlbumDetail {
    pub album: Album,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    pub id: TrackId,
    pub title: String,
    pub album: Option<String>,
    pub album_id: Option<AlbumId>,
    pub artist: Option<String>,
    pub artist_id: Option<ArtistId>,
    pub track_number: Option<u32>,
    pub disc_number: Option<u32>,
    pub year: Option<u16>,
    pub genre: Option<String>,
    pub duration: Option<Duration>,
    pub cover_art: Option<CoverArtId>,
}
