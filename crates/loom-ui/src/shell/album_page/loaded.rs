use std::time::Duration;

use loom_domain::{Album, AlbumDetail, CoverArtId, Track};

use super::{SUMMARY_SEPARATOR, release, title};
use crate::shell::known_pages::KnownAlbum;

const FEATURING_PREFIX: &str = "feat.";
const SONG_SINGULAR: &str = "song";
const SONG_PLURAL: &str = "songs";
const MINUTES_SUFFIX: &str = "min";
const SECONDS_PER_MINUTE: u64 = 60;

pub(super) struct TrackRow {
    pub(super) number: String,
    pub(super) title: String,
    pub(super) featuring: Option<String>,
    pub(super) duration: String,
    pub(super) search: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Songs {
    Here,
    Coming,
    Missing,
}

pub(super) struct LoadedAlbum {
    pub(super) album: Album,
    pub(super) songs: Songs,
    pub(super) title: String,
    pub(super) artist_cover: Option<CoverArtId>,
    pub(super) details: String,
    pub(super) cover_art: Option<CoverArtId>,
    pub(super) tracks: Vec<Track>,
    pub(super) rows: Vec<TrackRow>,
}

impl From<AlbumDetail> for LoadedAlbum {
    fn from(detail: AlbumDetail) -> Self {
        let rows = detail
            .tracks
            .iter()
            .enumerate()
            .map(|(index, track)| {
                let (title, featuring) = title::split_featuring(&track.title);
                TrackRow {
                    number: track
                        .track_number
                        .map_or_else(|| (index + 1).to_string(), |number| number.to_string()),
                    title: title.to_owned(),
                    featuring: featuring.map(|artists| format!("{FEATURING_PREFIX} {artists}")),
                    duration: track.duration.map_or_else(String::new, format_duration),
                    search: track.title.to_lowercase(),
                }
            })
            .collect();

        Self {
            title: detail.album.name.clone(),
            songs: Songs::Here,
            details: details(&detail.album, Some(counts(&detail))),
            artist_cover: None,
            cover_art: detail.album.cover_art.clone(),
            album: detail.album,
            tracks: detail.tracks,
            rows,
        }
    }
}

impl From<KnownAlbum> for LoadedAlbum {
    fn from(known: KnownAlbum) -> Self {
        let KnownAlbum { album, tracks } = known;
        if let Some(tracks) = tracks {
            return Self::from(AlbumDetail { album, tracks });
        }
        Self {
            title: album.name.clone(),
            songs: Songs::Coming,
            details: details(&album, listed_counts(&album)),
            artist_cover: None,
            cover_art: album.cover_art.clone(),
            album,
            tracks: Vec::new(),
            rows: Vec::new(),
        }
    }
}

pub(in crate::shell) fn format_duration(duration: Duration) -> String {
    let seconds = duration.as_secs();
    format!(
        "{}:{:02}",
        seconds / SECONDS_PER_MINUTE,
        seconds % SECONDS_PER_MINUTE
    )
}

fn counts(detail: &AlbumDetail) -> String {
    let duration = detail.tracks.iter().filter_map(|track| track.duration);
    counted(detail.tracks.len(), duration.sum())
}

fn listed_counts(album: &Album) -> Option<String> {
    let songs = usize::try_from(album.track_count?).ok()?;
    Some(counted(songs, album.duration?))
}

fn counted(songs: usize, duration: Duration) -> String {
    let noun = if songs == 1 {
        SONG_SINGULAR
    } else {
        SONG_PLURAL
    };
    let minutes = duration.as_secs().div_ceil(SECONDS_PER_MINUTE);
    format!("{songs} {noun}, {minutes} {MINUTES_SUFFIX}")
}

fn details(album: &Album, counts: Option<String>) -> String {
    release::special_types(&album.metadata)
        .chain(album.year.map(|year| year.to_string()))
        .chain(release::original_release(album))
        .chain(counts)
        .chain(release::record_labels(&album.metadata))
        .collect::<Vec<_>>()
        .join(SUMMARY_SEPARATOR)
}
