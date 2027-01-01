mod album;
mod album_list;
mod album_metadata;
mod artist_info;
mod artists;
mod bookmarks;
mod credits;
mod directories;
mod genres;
mod lyrics;
mod music_folders;
mod play_queue;
mod playlists;
mod podcasts;
mod radio;
mod scan_status;
mod search;
mod shares;
mod song_lists;
mod starred;

pub(crate) use album::{AlbumDetailPayload, SongDetailPayload, SongPayload};
pub(crate) use album_list::{AlbumHeader, AlbumListPayload};
pub(crate) use artist_info::ArtistInfoPayload;
pub(crate) use artists::{ArtistDetailPayload, ArtistPayload, ArtistsPayload};
pub(crate) use bookmarks::BookmarksPayload;
pub(crate) use directories::{DirectoryPayload, IndexesPayload};
pub(crate) use genres::GenresPayload;
pub(crate) use lyrics::{ClassicLyricsPayload, LyricsListPayload};
pub(crate) use music_folders::MusicFoldersPayload;
pub(crate) use play_queue::{PlayQueueByIndexPayload, PlayQueuePayload};
pub(crate) use playlists::{CreatedPlaylistPayload, PlaylistDetailPayload, PlaylistsPayload};
pub(crate) use podcasts::{NewestPodcastsPayload, PodcastEpisodePayload, PodcastsPayload};
pub(crate) use radio::RadioStationsPayload;
pub(crate) use scan_status::{ScanStatusPayload, UserPayload};
pub(crate) use search::SearchPayload;
pub(crate) use shares::SharesPayload;
pub(crate) use song_lists::{
    ArtistSimilarSongsPayload, RandomSongsPayload, SimilarSongsPayload, TopSongsPayload,
};
pub(crate) use starred::StarredPayload;

use jiff::Timestamp;
use loom_domain::{Decibels, Favorite, InvalidLoudness, Peak, Rating, ReplayGain};
use serde::Deserialize;
use serde::de::IgnoredAny;

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub(crate) enum WireId {
    Number(u64),
    Text(String),
}

impl From<WireId> for String {
    fn from(id: WireId) -> Self {
        match id {
            WireId::Number(number) => number.to_string(),
            WireId::Text(text) => text,
        }
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReplayGainPayload {
    track_gain: Option<f32>,
    album_gain: Option<f32>,
    track_peak: Option<f32>,
    album_peak: Option<f32>,
}

impl From<ReplayGainPayload> for ReplayGain {
    fn from(payload: ReplayGainPayload) -> Self {
        Self {
            track_gain: loudness(payload.track_gain, Decibels::try_from),
            album_gain: loudness(payload.album_gain, Decibels::try_from),
            track_peak: loudness(payload.track_peak, Peak::try_from),
            album_peak: loudness(payload.album_peak, Peak::try_from),
        }
    }
}

fn loudness<T>(
    value: Option<f32>,
    parse: impl FnOnce(f32) -> Result<T, InvalidLoudness>,
) -> Option<T> {
    parse(value?)
        .inspect_err(|error| tracing::warn!(%error, "ignoring invalid ReplayGain data"))
        .ok()
}

fn favorite(starred: Option<&IgnoredAny>) -> Favorite {
    match starred {
        Some(_) => Favorite::Starred,
        None => Favorite::Unstarred,
    }
}

fn last_played(played: Option<&str>) -> Option<Timestamp> {
    played?
        .parse()
        .inspect_err(|error| tracing::warn!(%error, "ignoring an invalid last played date"))
        .ok()
}

fn known_year(year: Option<u16>) -> Option<u16> {
    year.filter(|&year| year != 0)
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
