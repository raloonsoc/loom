use std::time::Duration;

use crate::id::{CoverArtId, PlaylistId};
use crate::library::Track;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PlaylistVisibility {
    #[default]
    Private,
    Public,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Playlist {
    pub id: PlaylistId,
    pub name: String,
    pub owner: Option<String>,
    pub comment: Option<String>,
    pub track_count: u32,
    pub duration: Duration,
    pub cover_art: Option<CoverArtId>,
    pub visibility: PlaylistVisibility,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistDetail {
    pub playlist: Playlist,
    pub tracks: Vec<Track>,
}
