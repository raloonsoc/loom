use std::sync::Arc;

use loom_cache::{CacheError, PlaylistSortStore};
use loom_domain::{PlaylistId, PlaylistSort, ServerId};

pub trait PlaylistSorts: Send + Sync {
    /// # Errors
    ///
    /// Returns [`CacheError`] when the saved choice cannot be read.
    fn load(&self, playlist: &PlaylistId) -> Result<PlaylistSort, CacheError>;

    /// # Errors
    ///
    /// Returns [`CacheError`] when the choice cannot be saved.
    fn save(&self, playlist: &PlaylistId, sort: PlaylistSort) -> Result<(), CacheError>;
}

pub struct ServerPlaylistSorts {
    store: Arc<PlaylistSortStore>,
    server: ServerId,
}

impl ServerPlaylistSorts {
    #[must_use]
    pub fn new(store: Arc<PlaylistSortStore>, server: ServerId) -> Self {
        Self { store, server }
    }
}

impl PlaylistSorts for ServerPlaylistSorts {
    fn load(&self, playlist: &PlaylistId) -> Result<PlaylistSort, CacheError> {
        self.store.load(&self.server, playlist)
    }

    fn save(&self, playlist: &PlaylistId, sort: PlaylistSort) -> Result<(), CacheError> {
        self.store.save(&self.server, playlist, sort)
    }
}
