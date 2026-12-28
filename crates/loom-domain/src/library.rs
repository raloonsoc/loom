use std::num::NonZeroU64;
use std::ops::Not;
use std::time::Duration;

use jiff::Timestamp;

use crate::album_metadata::AlbumMetadata;
use crate::credits::{ArtistCredits, Contributor};
use crate::id::{AlbumId, ArtistId, CoverArtId, DirectoryId, MusicFolderId, TrackId};
use crate::radio::StationUrl;
use crate::rating::Rating;
use crate::replay_gain::ReplayGain;
use crate::track_format::TrackFormat;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Favorite {
    #[default]
    Unstarred,
    Starred,
}

impl Not for Favorite {
    type Output = Self;

    fn not(self) -> Self {
        match self {
            Self::Unstarred => Self::Starred,
            Self::Starred => Self::Unstarred,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Artist {
    pub id: ArtistId,
    pub name: String,
    pub album_count: Option<u32>,
    pub cover_art: Option<CoverArtId>,
    pub favorite: Favorite,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ArtistInfo {
    pub biography: Option<String>,
    pub similar_artists: Vec<Artist>,
    pub last_fm_url: Option<String>,
    pub music_brainz_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicFolder {
    pub id: MusicFolderId,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    pub id: DirectoryId,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FolderContents {
    pub folders: Vec<Folder>,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Genre {
    pub name: String,
    pub album_count: Option<u32>,
    pub track_count: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Album {
    pub id: AlbumId,
    pub name: String,
    pub artists: ArtistCredits,
    pub year: Option<u16>,
    pub genres: Vec<String>,
    pub track_count: Option<u32>,
    pub duration: Option<Duration>,
    pub cover_art: Option<CoverArtId>,
    pub rating: Rating,
    pub favorite: Favorite,
    pub last_played: Option<Timestamp>,
    pub metadata: AlbumMetadata,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtistDetail {
    pub artist: Artist,
    pub albums: Vec<Album>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlbumDetail {
    pub album: Album,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackCount(pub NonZeroU64);

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LibraryItems {
    pub artists: Vec<Artist>,
    pub albums: Vec<Album>,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    pub id: TrackId,
    pub title: String,
    pub album: Option<String>,
    pub album_id: Option<AlbumId>,
    pub artists: ArtistCredits,
    pub album_artists: ArtistCredits,
    pub contributors: Vec<Contributor>,
    pub track_number: Option<u32>,
    pub disc_number: Option<u32>,
    pub year: Option<u16>,
    pub genre: Option<String>,
    pub duration: Option<Duration>,
    pub cover_art: Option<CoverArtId>,
    pub favorite: Favorite,
    pub rating: Rating,
    pub replay_gain: ReplayGain,
    pub format: TrackFormat,
    pub last_played: Option<Timestamp>,
    pub origin: TrackOrigin,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum TrackOrigin {
    #[default]
    Library,
    Radio(StationUrl),
    Podcast,
}

impl Track {
    #[must_use]
    pub const fn is_live(&self) -> bool {
        matches!(self.origin, TrackOrigin::Radio(_))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn negating_a_favorite_flips_it_back_and_forth() {
        assert_eq!(!Favorite::Unstarred, Favorite::Starred);
        assert_eq!(!!Favorite::Starred, Favorite::Starred);
    }
}
