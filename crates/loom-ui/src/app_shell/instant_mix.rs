use std::sync::Arc;

use gpui_kit::{AppContext, Context, Entity, EventEmitter, Task};
use loom_domain::{ArtistId, Track};
use loom_subsonic::{RandomSongFilter, SongCount, SubsonicError};

use super::player_bar::PlayerBar;
use crate::music_library::MusicLibrary;

pub(super) const MIX_SIZE: u16 = 50;
const NO_TRACK_MIX: &str = "No mix is available for this song.";
const NO_ARTIST_MIX: &str = "No mix is available for this artist.";
const NO_LIBRARY_SONGS: &str = "The server has no songs to shuffle.";
const MIX_FAILED: &str = "Couldn't start the mix.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum MixSeed {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct MixUnavailable(pub(super) &'static str);

pub(super) struct InstantMix {
    library: Arc<dyn MusicLibrary>,
    player: Option<Entity<PlayerBar>>,
    fetching: Option<Task<()>>,
}

impl EventEmitter<MixUnavailable> for InstantMix {}

impl InstantMix {
    pub(super) fn new(library: Arc<dyn MusicLibrary>, player: Option<Entity<PlayerBar>>) -> Self {
        Self {
            library,
            player,
            fetching: None,
        }
    }

    pub(super) fn start(&mut self, seed: MixSeed, cx: &mut Context<Self>) {
        let Ok(count) = SongCount::new(MIX_SIZE) else {
            return;
        };
        let library = Arc::clone(&self.library);
        self.fetching = Some(cx.spawn(async move |mix, cx| {
            let (seed, result) = cx
                .background_spawn(async move {
                    let result = seed.fetch(library.as_ref(), count);
                    (seed, result)
                })
                .await;
            if mix
                .update(cx, |mix, cx| mix.finish(seed, result, cx))
                .is_err()
            {
                tracing::debug!("the mix closed before its songs loaded");
            }
        }));
    }

    fn finish(
        &mut self,
        seed: MixSeed,
        result: Result<Vec<Track>, SubsonicError>,
        cx: &mut Context<Self>,
    ) {
        let message = seed.empty_message();
        let songs = match result {
            Ok(songs) => songs,
            Err(error) => {
                tracing::warn!(%error, "could not load the songs for a mix");
                cx.emit(MixUnavailable(MIX_FAILED));
                return;
            }
        };
        let Some(queue) = seed.queue(songs) else {
            cx.emit(MixUnavailable(message));
            return;
        };
        if let Some(player) = &self.player {
            player.update(cx, |player, _| player.play(queue, 0));
        }
    }
}

#[cfg(test)]
mod tests;
