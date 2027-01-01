use crate::ListeningHistory;
use crate::LyricsIndex;
use crate::PlaylistCovers;
use crate::PlaylistSorts;
use crate::ScrobbleBacklog;
use loom_cache::{CacheError, LyricsMatch, PendingScrobble, PendingScrobbleId};
use loom_domain::{Listen, Lyrics, PlaylistId, PlaylistSort, SearchQuery, Track, TrackId};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

#[derive(Default)]
pub struct MemoryLyricsIndex {
    kept: Mutex<Vec<(Track, Lyrics)>>,
}

impl MemoryLyricsIndex {
    pub fn kept(&self) -> Vec<TrackId> {
        self.kept
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .map(|(track, _)| track.id.clone())
            .collect()
    }
}

impl LyricsIndex for MemoryLyricsIndex {
    fn keep(&self, track: &Track, lyrics: &Lyrics) -> Result<(), CacheError> {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        kept.retain(|(kept, _)| kept.id != track.id);
        kept.push((track.clone(), lyrics.clone()));
        Ok(())
    }

    fn search(&self, query: &SearchQuery, limit: usize) -> Result<Vec<LyricsMatch>, CacheError> {
        let needle = query.as_ref().to_lowercase();
        let kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(kept
            .iter()
            .filter_map(|(track, lyrics)| {
                let Lyrics::Synced(synced) = lyrics else {
                    return None;
                };
                let hits = synced
                    .lines()
                    .iter()
                    .filter(|line| line.text.to_lowercase().contains(&needle))
                    .collect::<Vec<_>>();
                let first = hits.first()?.start;
                Some(LyricsMatch {
                    track: track.clone(),
                    lines: hits.len(),
                    first: Some(first),
                })
            })
            .take(limit)
            .collect())
    }
}

#[derive(Default)]
pub struct MemoryBacklog {
    next_id: AtomicI64,
    plays: Mutex<Vec<PendingScrobble>>,
}

impl MemoryBacklog {
    pub fn plays(&self) -> Vec<PendingScrobble> {
        self.plays
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl ScrobbleBacklog for MemoryBacklog {
    fn keep(&self, track: &TrackId, started_at: SystemTime) -> Result<(), CacheError> {
        let id = PendingScrobbleId::from(self.next_id.fetch_add(1, Ordering::SeqCst));
        self.plays
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(PendingScrobble {
                id,
                track: track.clone(),
                started_at,
            });
        Ok(())
    }

    fn pending(&self) -> Result<Vec<PendingScrobble>, CacheError> {
        Ok(self.plays())
    }

    fn remove(&self, id: PendingScrobbleId) -> Result<(), CacheError> {
        self.plays
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|play| play.id != id);
        Ok(())
    }
}

#[derive(Default)]
pub struct MemoryHistory {
    listens: Mutex<Vec<Listen>>,
    broken: AtomicBool,
}

impl MemoryHistory {
    pub fn listens(&self) -> Vec<Listen> {
        self.listens
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn break_down(&self) {
        self.broken.store(true, Ordering::SeqCst);
    }

    fn check(&self) -> Result<(), CacheError> {
        if self.broken.load(Ordering::SeqCst) {
            return Err(CacheError::CoverArt(std::io::Error::other(
                "the fixture history is broken",
            )));
        }
        Ok(())
    }
}

impl ListeningHistory for MemoryHistory {
    fn keep(&self, listen: &Listen) -> Result<(), CacheError> {
        self.check()?;
        self.listens
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(listen.clone());
        Ok(())
    }

    fn since(&self, earliest: SystemTime) -> Result<Vec<Listen>, CacheError> {
        self.check()?;
        Ok(self
            .listens()
            .into_iter()
            .filter(|listen| listen.started_at >= earliest)
            .collect())
    }

    fn clear(&self) -> Result<(), CacheError> {
        self.check()?;
        self.listens
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
        Ok(())
    }
}

#[derive(Default)]
pub struct MemoryPlaylistCovers {
    saved: Mutex<HashMap<PlaylistId, Vec<u8>>>,
}

impl MemoryPlaylistCovers {
    pub fn saved(&self, playlist: &PlaylistId) -> Option<Vec<u8>> {
        self.saved
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(playlist)
            .cloned()
    }
}

impl PlaylistCovers for MemoryPlaylistCovers {
    fn load(&self, playlist: &PlaylistId) -> Result<Option<Vec<u8>>, CacheError> {
        Ok(self.saved(playlist))
    }

    fn save(&self, playlist: &PlaylistId, image: &[u8]) -> Result<(), CacheError> {
        self.saved
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(playlist.clone(), image.to_vec());
        Ok(())
    }

    fn remove(&self, playlist: &PlaylistId) -> Result<(), CacheError> {
        self.saved
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(playlist);
        Ok(())
    }
}

#[derive(Default)]
pub struct MemoryPlaylistSorts {
    saved: Mutex<HashMap<PlaylistId, PlaylistSort>>,
}

impl PlaylistSorts for MemoryPlaylistSorts {
    fn load(&self, playlist: &PlaylistId) -> Result<PlaylistSort, CacheError> {
        Ok(self
            .saved
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(playlist)
            .copied()
            .unwrap_or_default())
    }

    fn save(&self, playlist: &PlaylistId, sort: PlaylistSort) -> Result<(), CacheError> {
        self.saved
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(playlist.clone(), sort);
        Ok(())
    }
}
