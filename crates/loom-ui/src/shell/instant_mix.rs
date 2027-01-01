use std::sync::Arc;

use loom_domain::{AlbumId, ArtistId, Track};
use loom_subsonic::{RandomSongFilter, SongCount, SubsonicError};

use super::Shell;
use super::artist_songs;
use super::library::PageId;
use super::player_bar::random_seed;
use crate::MusicLibrary;
use crate::background::{Change, Task};

pub(super) const MIX_SIZE: u16 = 50;
const MIX_TASK: &str = "loom-instant-mix";
const NO_TRACK_MIX: &str = "No mix is available for this song.";
const NO_ARTIST_MIX: &str = "No mix is available for this artist.";
const NO_LIBRARY_SONGS: &str = "The server has no songs to shuffle.";
const MIX_FAILED: &str = "Couldn't start the mix.";
const NO_ARTIST_SONGS: &str = "This artist has no songs.";
const PLAY_FAILED: &str = "Couldn't play this artist.";
const NO_ALBUM_SONGS: &str = "This album has no songs.";
const ALBUM_FAILED: &str = "Couldn't play this album.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MixSeed {
    Track(Box<Track>),
    Artist(ArtistId),
    Library,
}

impl MixSeed {
    const fn empty_message(&self) -> &'static str {
        match self {
            Self::Track(_) => NO_TRACK_MIX,
            Self::Artist(_) => NO_ARTIST_MIX,
            Self::Library => NO_LIBRARY_SONGS,
        }
    }

    pub(super) fn fetch(
        &self,
        library: &dyn MusicLibrary,
        count: SongCount,
    ) -> Result<Vec<Track>, SubsonicError> {
        match self {
            Self::Track(track) => library.similar_songs(&track.id, count),
            Self::Artist(artist) => library.artist_similar_songs(artist, count),
            Self::Library => library.random_songs(&RandomSongFilter::default(), count),
        }
    }

    pub(super) fn queue(self, songs: Vec<Track>) -> Option<Vec<Track>> {
        let songs: Vec<Track> = match &self {
            Self::Track(seed) => songs
                .into_iter()
                .filter(|song| song.id != seed.id)
                .collect(),
            Self::Artist(_) | Self::Library => songs,
        };
        if songs.is_empty() {
            return None;
        }
        Some(match self {
            Self::Track(seed) => std::iter::once(*seed).chain(songs).collect(),
            Self::Artist(_) | Self::Library => songs,
        })
    }
}

#[derive(Default)]
pub(crate) struct InstantMix {
    fetching: Option<Task>,
    request: u64,
}

impl InstantMix {
    fn next_request(&mut self) -> u64 {
        self.request = self.request.wrapping_add(1);
        self.request
    }
}

type Found = Result<Option<Vec<Track>>, SubsonicError>;

#[derive(Clone, Copy)]
struct Messages {
    empty: &'static str,
    failed: &'static str,
}

impl Shell {
    pub fn start_mix(&mut self, seed: MixSeed) {
        let Ok(count) = SongCount::new(MIX_SIZE) else {
            return;
        };
        let messages = Messages {
            empty: seed.empty_message(),
            failed: MIX_FAILED,
        };
        self.play_once_found(messages, move |library| {
            let songs = seed.fetch(library, count)?;
            match seed {
                MixSeed::Artist(artist) if songs.is_empty() => {
                    artist_songs::own_mix(library, &artist, count, random_seed()).map(non_empty)
                }
                seed => Ok(seed.queue(songs)),
            }
        });
    }

    pub(in crate::shell) fn play_artist(&mut self, artist: ArtistId, name: String) {
        let Ok(count) = SongCount::new(MIX_SIZE) else {
            return;
        };
        let messages = Messages {
            empty: NO_ARTIST_SONGS,
            failed: PLAY_FAILED,
        };
        self.play_once_found(messages, move |library| {
            artist_songs::best_known(library, &artist, &name, count).map(non_empty)
        });
    }

    pub(in crate::shell) fn play_album(&mut self, album: AlbumId) {
        let messages = Messages {
            empty: NO_ALBUM_SONGS,
            failed: ALBUM_FAILED,
        };
        self.play_once_found(messages, move |library| {
            library.album(&album).map(|album| non_empty(album.tracks))
        });
    }

    fn play_once_found(
        &mut self,
        messages: Messages,
        find: impl FnOnce(&dyn MusicLibrary) -> Found + Send + 'static,
    ) {
        let Some((owner, library)) = self
            .browser()
            .map(|browser| (browser.id, Arc::clone(&browser.library)))
        else {
            return;
        };
        let Some(request) = self
            .browser_owned_mut(owner)
            .map(|browser| browser.mix.next_request())
        else {
            return;
        };
        let background = self.background.clone();
        let scheduled = background.run(
            MIX_TASK,
            move || find(library.as_ref()),
            move |shell, found, _| shell.play_found(owner, request, messages, found),
        );
        match scheduled {
            Ok(task) => {
                if let Some(browser) = self.browser_owned_mut(owner) {
                    browser.mix.fetching = Some(task);
                }
            }
            Err(error) => {
                tracing::warn!(%error, "could not schedule finding the songs to play");
                if let Some(browser) = self.browser_owned_mut(owner) {
                    browser.mix.fetching = None;
                }
                self.show_notice(messages.failed);
            }
        }
    }

    fn play_found(
        &mut self,
        owner: PageId,
        request: u64,
        messages: Messages,
        found: Found,
    ) -> Change {
        let Some(browser) = self
            .browser_owned_mut(owner)
            .filter(|browser| browser.mix.request == request)
        else {
            return Change::Silent;
        };
        browser.mix.fetching = None;
        match found {
            Ok(Some(queue)) => self.play_tracks(queue, 0),
            Ok(None) => self.show_notice(messages.empty),
            Err(error) => {
                tracing::warn!(%error, "could not load the songs to play");
                self.show_notice(messages.failed);
            }
        }
        Change::Visible
    }
}

fn non_empty(songs: Vec<Track>) -> Option<Vec<Track>> {
    (!songs.is_empty()).then_some(songs)
}

#[cfg(test)]
mod tests;
