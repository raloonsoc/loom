use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

use loom_cache::{CacheError, Database, PendingScrobble, PendingScrobbleId};
use loom_domain::{ServerId, TrackId};

pub trait ScrobbleBacklog: Send + Sync {
    /// # Errors
    ///
    /// Returns [`CacheError`] when the play cannot be stored.
    fn keep(&self, track: &TrackId, started_at: SystemTime) -> Result<(), CacheError>;

    /// # Errors
    ///
    /// Returns [`CacheError`] when the stored plays cannot be read.
    fn pending(&self) -> Result<Vec<PendingScrobble>, CacheError>;

    /// # Errors
    ///
    /// Returns [`CacheError`] when the play cannot be removed.
    fn remove(&self, id: PendingScrobbleId) -> Result<(), CacheError>;
}

pub struct ServerBacklog {
    database: Arc<Mutex<Database>>,
    server: ServerId,
}

impl ServerBacklog {
    #[must_use]
    pub fn new(database: Arc<Mutex<Database>>, server: ServerId) -> Self {
        Self { database, server }
    }
}

impl ScrobbleBacklog for ServerBacklog {
    fn keep(&self, track: &TrackId, started_at: SystemTime) -> Result<(), CacheError> {
        self.database
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .keep_scrobble(&self.server, track, started_at)
            .map(drop)
    }

    fn pending(&self) -> Result<Vec<PendingScrobble>, CacheError> {
        self.database
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pending_scrobbles(&self.server)
    }

    fn remove(&self, id: PendingScrobbleId) -> Result<(), CacheError> {
        self.database
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove_scrobble(id)
    }
}
