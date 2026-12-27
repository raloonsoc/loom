use std::sync::Arc;

use loom_domain::{ArtistId, Track};
use loom_subsonic::{RandomSongFilter, SongCount, SubsonicError};

use super::Shell;
use super::library::PageId;
use crate::MusicLibrary;
use crate::background::{Change, Task};

pub(super) const MIX_SIZE: u16 = 50;
const MIX_TASK: &str = "loom-instant-mix";
const NO_TRACK_MIX: &str = "No mix is available for this song.";
const NO_ARTIST_MIX: &str = "No mix is available for this artist.";
const NO_LIBRARY_SONGS: &str = "The server has no songs to shuffle.";
const MIX_FAILED: &str = "Couldn't start the mix.";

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

impl Shell {
    pub fn start_mix(&mut self, seed: MixSeed) {
        let Ok(count) = SongCount::new(MIX_SIZE) else {
            return;
        };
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
            move || {
                let result = seed.fetch(library.as_ref(), count);
                (seed, result)
            },
            move |shell, (seed, result), _| shell.finish_mix(owner, request, seed, result),
        );
        match scheduled {
            Ok(task) => {
                if let Some(browser) = self.browser_owned_mut(owner) {
                    browser.mix.fetching = Some(task);
                }
            }
            Err(error) => {
                tracing::warn!(%error, "could not schedule the mix");
                if let Some(browser) = self.browser_owned_mut(owner) {
                    browser.mix.fetching = None;
                }
                self.show_notice(MIX_FAILED);
            }
        }
    }

    fn finish_mix(
        &mut self,
        owner: PageId,
        request: u64,
        seed: MixSeed,
        result: Result<Vec<Track>, SubsonicError>,
    ) -> Change {
        let message = seed.empty_message();
        let songs = match result {
            Ok(songs) => songs,
            Err(error) => {
                tracing::warn!(%error, "could not load the songs for a mix");
                return self.fail_mix(owner, request, MIX_FAILED);
            }
        };
        let Some(queue) = seed.queue(songs) else {
            return self.fail_mix(owner, request, message);
        };
        let Some(browser) = self.browser_owned_mut(owner) else {
            return Change::Silent;
        };
        if browser.mix.request != request {
            return Change::Silent;
        }
        browser.mix.fetching = None;
        self.play_tracks(queue, 0);
        Change::Visible
    }

    fn fail_mix(&mut self, owner: PageId, request: u64, message: &str) -> Change {
        let Some(browser) = self.browser_owned_mut(owner) else {
            return Change::Silent;
        };
        if browser.mix.request != request {
            return Change::Silent;
        }
        browser.mix.fetching = None;
        self.show_notice(message);
        Change::Visible
    }
}

#[cfg(test)]
mod tests;
