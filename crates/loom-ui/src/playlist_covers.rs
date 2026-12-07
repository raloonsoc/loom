use std::sync::Arc;

use loom_cache::{CacheError, PlaylistCoverStore};
use loom_domain::{PlaylistId, ServerId};

pub trait PlaylistCovers: Send + Sync {
    /// # Errors
    ///
    /// Returns [`CacheError`] when a saved cover cannot be read.
    fn load(&self, playlist: &PlaylistId) -> Result<Option<Vec<u8>>, CacheError>;

    /// # Errors
    ///
    /// Returns [`CacheError`] when the cover cannot be saved.
    fn save(&self, playlist: &PlaylistId, image: &[u8]) -> Result<(), CacheError>;

    /// # Errors
    ///
    /// Returns [`CacheError`] when the saved cover cannot be removed.
    fn remove(&self, playlist: &PlaylistId) -> Result<(), CacheError>;
}

pub struct ServerPlaylistCovers {
    store: Arc<PlaylistCoverStore>,
    server: ServerId,
}

impl ServerPlaylistCovers {
    #[must_use]
    pub fn new(store: Arc<PlaylistCoverStore>, server: ServerId) -> Self {
        Self { store, server }
    }
}

impl PlaylistCovers for ServerPlaylistCovers {
    fn load(&self, playlist: &PlaylistId) -> Result<Option<Vec<u8>>, CacheError> {
        self.store.load(&self.server, playlist)
    }

    fn save(&self, playlist: &PlaylistId, image: &[u8]) -> Result<(), CacheError> {
        self.store.save(&self.server, playlist, image)
    }

    fn remove(&self, playlist: &PlaylistId) -> Result<(), CacheError> {
        self.store.remove(&self.server, playlist)
    }
}
