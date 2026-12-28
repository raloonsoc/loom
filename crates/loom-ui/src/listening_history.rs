use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

use loom_cache::{CacheError, Database};
use loom_domain::{LISTEN_RETENTION, Listen, ServerId};

pub trait ListeningHistory: Send + Sync {
    /// # Errors
    ///
    /// Returns [`CacheError`] when the listen cannot be stored.
    fn keep(&self, listen: &Listen) -> Result<(), CacheError>;

    /// # Errors
    ///
    /// Returns [`CacheError`] when the stored listens cannot be read.
    fn since(&self, earliest: SystemTime) -> Result<Vec<Listen>, CacheError>;

    /// # Errors
    ///
    /// Returns [`CacheError`] when the stored listens cannot be deleted.
    fn clear(&self) -> Result<(), CacheError>;
}

pub struct ServerHistory {
    database: Arc<Mutex<Database>>,
    server: ServerId,
}

impl ServerHistory {
    #[must_use]
    pub fn new(database: Arc<Mutex<Database>>, server: ServerId) -> Self {
        Self { database, server }
    }
}

impl ListeningHistory for ServerHistory {
    fn keep(&self, listen: &Listen) -> Result<(), CacheError> {
        let database = self.database.lock().unwrap_or_else(PoisonError::into_inner);
        database.keep_listen(&self.server, listen)?;
        let oldest_kept = listen
            .started_at
            .checked_sub(LISTEN_RETENTION)
            .unwrap_or(SystemTime::UNIX_EPOCH);
        database.prune_listens(&self.server, oldest_kept)
    }

    fn since(&self, earliest: SystemTime) -> Result<Vec<Listen>, CacheError> {
        self.database
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .listens_since(&self.server, earliest)
    }

    fn clear(&self) -> Result<(), CacheError> {
        self.database
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear_listens(&self.server)
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use loom_cache::Database;
    use loom_domain::{CredentialKind, LISTEN_RETENTION, Listen, ListenEnd, ServerUrl, TrackId};

    use super::{ListeningHistory, ServerHistory};

    const URL: &str = "https://music.example.com";
    const USERNAME: &str = "alice";
    const NOW: Duration = Duration::from_hours(500_000);
    const PAST_RETENTION: Duration = Duration::from_mins(1);

    fn listen(started_at: SystemTime) -> Result<Listen, Box<dyn Error>> {
        Ok(Listen {
            track: TrackId::try_from("track-a")?,
            started_at,
            heard: Duration::from_secs(90),
            length: None,
            end: ListenEnd::Other,
        })
    }

    #[test]
    fn keeping_a_listen_drops_the_ones_older_than_the_retention() -> Result<(), Box<dyn Error>> {
        let database = Database::open_in_memory()?;
        let server = database.add_server(
            &ServerUrl::try_from(URL)?,
            USERNAME,
            CredentialKind::Password,
        )?;
        let history = ServerHistory::new(Arc::new(Mutex::new(database)), server.id);
        let now = UNIX_EPOCH + NOW;
        history.keep(&listen(now - LISTEN_RETENTION - PAST_RETENTION)?)?;

        history.keep(&listen(now)?)?;

        assert_eq!(history.since(UNIX_EPOCH)?, [listen(now)?]);
        Ok(())
    }
}
