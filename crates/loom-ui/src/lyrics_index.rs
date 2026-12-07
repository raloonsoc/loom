use std::sync::{Arc, Mutex, PoisonError};

use loom_cache::{CacheError, Database, LyricsMatch};
use loom_domain::{Lyrics, SearchQuery, ServerId, Track};

pub trait LyricsIndex: Send + Sync {
    /// # Errors
    ///
    /// Returns [`CacheError`] when the lyrics cannot be stored.
    fn keep(&self, track: &Track, lyrics: &Lyrics) -> Result<(), CacheError>;

    /// # Errors
    ///
    /// Returns [`CacheError`] when the stored lyrics cannot be searched.
    fn search(&self, query: &SearchQuery, limit: usize) -> Result<Vec<LyricsMatch>, CacheError>;
}

pub struct ServerLyricsIndex {
    database: Arc<Mutex<Database>>,
    server: ServerId,
}

impl ServerLyricsIndex {
    #[must_use]
    pub fn new(database: Arc<Mutex<Database>>, server: ServerId) -> Self {
        Self { database, server }
    }
}

impl LyricsIndex for ServerLyricsIndex {
    fn keep(&self, track: &Track, lyrics: &Lyrics) -> Result<(), CacheError> {
        self.database
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .keep_lyrics(&self.server, track, lyrics)
    }

    fn search(&self, query: &SearchQuery, limit: usize) -> Result<Vec<LyricsMatch>, CacheError> {
        self.database
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .search_lyrics(&self.server, query, limit)
    }
}
