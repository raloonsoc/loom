use std::time::{Duration, SystemTime, UNIX_EPOCH};

use loom_domain::{ServerId, TrackId};

use crate::database::Database;
use crate::error::{CacheError, InvalidRow};

const INSERT_SCROBBLE: &str = "INSERT INTO pending_scrobbles (server_id, track_id, started_at_ms) \
     VALUES (?1, ?2, ?3) RETURNING id";
const SELECT_SCROBBLES: &str = "SELECT id, track_id, started_at_ms FROM pending_scrobbles \
     WHERE server_id = ?1 ORDER BY id";
const DELETE_SCROBBLE: &str = "DELETE FROM pending_scrobbles WHERE id = ?1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PendingScrobbleId(i64);

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PendingScrobble {
    pub id: PendingScrobbleId,
    pub track: TrackId,
    pub started_at: SystemTime,
}

impl From<i64> for PendingScrobbleId {
    fn from(id: i64) -> Self {
        Self(id)
    }
}

struct ScrobbleRow {
    id: i64,
    track: String,
    started_at_ms: i64,
}

impl TryFrom<ScrobbleRow> for PendingScrobble {
    type Error = InvalidRow;

    fn try_from(row: ScrobbleRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: PendingScrobbleId(row.id),
            track: TrackId::try_from(row.track)?,
            started_at: UNIX_EPOCH + Duration::from_millis(u64::try_from(row.started_at_ms)?),
        })
    }
}

impl Database {
    /// # Errors
    ///
    /// Returns [`CacheError`] when the insert fails or the start time cannot
    /// be stored.
    #[tracing::instrument(skip_all, fields(server_id = %server, track = %track))]
    pub fn keep_scrobble(
        &self,
        server: &ServerId,
        track: &TrackId,
        started_at: SystemTime,
    ) -> Result<PendingScrobble, CacheError> {
        let started_at_ms = i64::try_from(
            started_at
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis(),
        )
        .map_err(InvalidRow::from)?;
        let id = self.connection.query_row(
            INSERT_SCROBBLE,
            rusqlite::params![server.as_ref(), track.as_ref(), started_at_ms],
            |row| row.get(0),
        )?;

        Ok(PendingScrobble {
            id: PendingScrobbleId(id),
            track: track.clone(),
            started_at,
        })
    }

    /// # Errors
    ///
    /// Returns [`CacheError`] when the query fails or a stored row is invalid.
    #[tracing::instrument(skip_all, fields(server_id = %server))]
    pub fn pending_scrobbles(&self, server: &ServerId) -> Result<Vec<PendingScrobble>, CacheError> {
        let mut statement = self.connection.prepare(SELECT_SCROBBLES)?;
        let rows = statement.query_map([server.as_ref()], |row| {
            Ok(ScrobbleRow {
                id: row.get(0)?,
                track: row.get(1)?,
                started_at_ms: row.get(2)?,
            })
        })?;

        rows.map(|row| PendingScrobble::try_from(row?).map_err(CacheError::from))
            .collect()
    }

    /// # Errors
    ///
    /// Returns [`CacheError`] when the delete fails.
    #[tracing::instrument(skip_all)]
    pub fn remove_scrobble(&self, id: PendingScrobbleId) -> Result<(), CacheError> {
        self.connection.execute(DELETE_SCROBBLE, [id.0])?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use loom_domain::{CredentialKind, Server, ServerUrl, TrackId};

    use super::Database;
    use crate::test_support::TemporaryDatabase;

    const URL: &str = "https://music.example.com";
    const USERNAME: &str = "alice";
    const TRACKS: [&str; 3] = ["track-a", "track-b", "track-c"];
    const FIRST_START_MS: u64 = 1_765_000_000_123;
    const MINUTE_MS: u64 = 60_000;

    fn server(database: &Database) -> Result<Server, Box<dyn Error>> {
        Ok(database.add_server(
            &ServerUrl::try_from(URL)?,
            USERNAME,
            CredentialKind::Password,
        )?)
    }

    fn started_at(index: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_millis(FIRST_START_MS + index * MINUTE_MS)
    }

    fn keep_all(database: &Database, server: &Server) -> Result<(), Box<dyn Error>> {
        for (index, track) in (0..).zip(TRACKS) {
            database.keep_scrobble(&server.id, &TrackId::try_from(track)?, started_at(index))?;
        }
        Ok(())
    }

    fn tracks_and_times(
        database: &Database,
        server: &Server,
    ) -> Result<Vec<(String, SystemTime)>, Box<dyn Error>> {
        Ok(database
            .pending_scrobbles(&server.id)?
            .into_iter()
            .map(|pending| (pending.track.to_string(), pending.started_at))
            .collect())
    }

    #[test]
    fn lists_kept_scrobbles_in_order_with_their_original_times() -> Result<(), Box<dyn Error>> {
        let database = Database::open_in_memory()?;
        let server = server(&database)?;

        keep_all(&database, &server)?;

        assert_eq!(
            tracks_and_times(&database, &server)?,
            (0..)
                .zip(TRACKS)
                .map(|(index, track)| (track.to_owned(), started_at(index)))
                .collect::<Vec<_>>()
        );
        Ok(())
    }

    #[test]
    fn a_removed_scrobble_is_no_longer_pending() -> Result<(), Box<dyn Error>> {
        let database = Database::open_in_memory()?;
        let server = server(&database)?;
        keep_all(&database, &server)?;
        let first = database
            .pending_scrobbles(&server.id)?
            .into_iter()
            .next()
            .ok_or("a pending scrobble")?;

        database.remove_scrobble(first.id)?;

        let remaining: Vec<String> = tracks_and_times(&database, &server)?
            .into_iter()
            .map(|(track, _)| track)
            .collect();
        assert_eq!(remaining, TRACKS[1..]);
        Ok(())
    }

    #[test]
    fn keeps_scrobbles_across_reopening_a_file_database() -> Result<(), Box<dyn Error>> {
        let temporary = TemporaryDatabase::new();
        let (server, kept) = {
            let database = Database::open(&temporary.path)?;
            let server = server(&database)?;
            keep_all(&database, &server)?;
            let kept = tracks_and_times(&database, &server)?;
            (server, kept)
        };

        let reopened = Database::open(&temporary.path)?;

        assert_eq!(tracks_and_times(&reopened, &server)?, kept);
        Ok(())
    }

    #[test]
    fn forgetting_a_server_drops_its_scrobbles() -> Result<(), Box<dyn Error>> {
        let database = Database::open_in_memory()?;
        let server = server(&database)?;
        keep_all(&database, &server)?;

        database.remove_server(&server.id)?;

        assert_eq!(database.pending_scrobbles(&server.id)?, Vec::new());
        Ok(())
    }
}
