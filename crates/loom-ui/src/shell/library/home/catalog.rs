use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

use loom_domain::{Listen, ListenEnd, Track, TrackId};
use loom_subsonic::{MAX_PAGE_SIZE, Page as ListPage, SubsonicError};

use crate::MusicLibrary;

const CATALOG_PAGES: u32 = 40;
const MOST_LOOKUPS: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Scope {
    WholeLibrary,
    MusicFolder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Extent {
    Complete,
    CutShort,
}

struct Listing {
    songs: Vec<Track>,
    extent: Extent,
}

pub(super) fn catalog(
    library: &dyn MusicLibrary,
    listens: &[Listen],
    scope: Scope,
) -> Result<Vec<Track>, SubsonicError> {
    let Listing { mut songs, extent } = match list_songs(library) {
        Ok(listing) => listing,
        Err(error @ SubsonicError::Server { .. }) => {
            tracing::debug!(%error, "the server does not list its songs");
            return Ok(Vec::new());
        }
        Err(error) => return Err(error),
    };
    if extent == Extent::CutShort {
        tracing::warn!(
            listed = songs.len(),
            "the library may have more songs than the daily mixes can list"
        );
    }
    if songs.is_empty() || scope == Scope::MusicFolder {
        return Ok(songs);
    }
    match library.starred() {
        Ok(starred) => songs.extend(starred.tracks),
        Err(error) => tracing::warn!(%error, "could not add the favorites to the mixes"),
    }
    if extent == Extent::CutShort {
        let played = played_beyond(&songs, listens);
        songs.extend(look_up(library, &played));
    }
    Ok(songs)
}

fn list_songs(library: &dyn MusicLibrary) -> Result<Listing, SubsonicError> {
    let mut songs = Vec::new();
    let mut listed = HashSet::new();
    let mut offset = 0;
    for _ in 0..CATALOG_PAGES {
        let Ok(page) = ListPage::new(MAX_PAGE_SIZE, offset) else {
            break;
        };
        let found = library.songs(page)?;
        offset += u32::try_from(found.len()).unwrap_or_default();
        let before = songs.len();
        songs.extend(
            found
                .into_iter()
                .filter(|song| listed.insert(song.id.clone())),
        );
        if songs.len() == before {
            return Ok(Listing {
                songs,
                extent: Extent::Complete,
            });
        }
    }
    Ok(Listing {
        songs,
        extent: Extent::CutShort,
    })
}

fn played_beyond(songs: &[Track], listens: &[Listen]) -> Vec<TrackId> {
    let listed: HashSet<&TrackId> = songs.iter().map(|song| &song.id).collect();
    let mut plays: HashMap<&TrackId, usize> = HashMap::new();
    for listen in listens {
        if listen.end != ListenEnd::Skipped && !listed.contains(&listen.track) {
            *plays.entry(&listen.track).or_default() += 1;
        }
    }
    let mut played: Vec<(&TrackId, usize)> = plays.into_iter().collect();
    played.sort_by_key(|&(track, times)| (Reverse(times), track));
    played
        .into_iter()
        .take(MOST_LOOKUPS)
        .map(|(track, _)| track.clone())
        .collect()
}

fn look_up(library: &dyn MusicLibrary, played: &[TrackId]) -> Vec<Track> {
    let mut found = Vec::with_capacity(played.len());
    for id in played {
        match library.song(id) {
            Ok(song) => found.push(song),
            Err(error @ SubsonicError::Server { .. }) => {
                tracing::debug!(%error, track = %id, "a played song is not on the server");
            }
            Err(error) => {
                tracing::warn!(%error, "could not add every played song to the mixes");
                break;
            }
        }
    }
    found
}
