use std::time::{Duration, SystemTime, UNIX_EPOCH};

use loom_domain::{Listen, ServerId, TrackId};

use crate::database::Database;
use crate::error::{CacheError, InvalidRow};

const INSERT_LISTEN: &str = "INSERT INTO listens \
     (server_id, track_id, started_at_ms, heard_ms, length_ms, ending) \
     VALUES (?1, ?2, ?3, ?4, ?5, ?6)";
const SELECT_LISTENS: &str = "SELECT track_id, started_at_ms, heard_ms, length_ms, ending \
     FROM listens WHERE server_id = ?1 AND started_at_ms >= ?2 ORDER BY started_at_ms, id";
const DELETE_LISTENS: &str = "DELETE FROM listens WHERE server_id = ?1";
const DELETE_OLD_LISTENS: &str = "DELETE FROM listens WHERE server_id = ?1 AND started_at_ms < ?2";

struct ListenRow {
    track: String,
    started_at_ms: i64,
    heard_ms: i64,
    length_ms: Option<i64>,
    ending: String,
}

fn milliseconds(duration: Duration) -> Result<i64, InvalidRow> {
    Ok(i64::try_from(duration.as_millis())?)
}

fn since_epoch(time: SystemTime) -> Result<i64, InvalidRow> {
    milliseconds(time.duration_since(UNIX_EPOCH).unwrap_or_default())
}

fn duration(stored: i64) -> Result<Duration, InvalidRow> {
    Ok(Duration::from_millis(u64::try_from(stored)?))
}

impl TryFrom<ListenRow> for Listen {
    type Error = InvalidRow;

    fn try_from(row: ListenRow) -> Result<Self, Self::Error> {
        Ok(Self {
            track: TrackId::try_from(row.track)?,
            started_at: UNIX_EPOCH + duration(row.started_at_ms)?,
            heard: duration(row.heard_ms)?,
            length: row.length_ms.map(duration).transpose()?,
            end: row.ending.parse()?,
        })
    }
}

impl Database {
    /// # Errors
    ///
    /// Returns [`CacheError`] when the insert fails or a time cannot be stored.
    #[tracing::instrument(skip_all, fields(server_id = %server, track = %listen.track))]
    pub fn keep_listen(&self, server: &ServerId, listen: &Listen) -> Result<(), CacheError> {
        self.connection.execute(
            INSERT_LISTEN,
            rusqlite::params![
                server.as_ref(),
                listen.track.as_ref(),
                since_epoch(listen.started_at)?,
                milliseconds(listen.heard)?,
                listen.length.map(milliseconds).transpose()?,
                listen.end.to_string()
            ],
        )?;

        Ok(())
    }

    /// # Errors
    ///
    /// Returns [`CacheError`] when the query fails or a stored row is invalid.
    #[tracing::instrument(skip_all, fields(server_id = %server))]
    pub fn listens_since(
        &self,
        server: &ServerId,
        earliest: SystemTime,
    ) -> Result<Vec<Listen>, CacheError> {
        let mut statement = self.connection.prepare(SELECT_LISTENS)?;
        let rows = statement.query_map(
            rusqlite::params![server.as_ref(), since_epoch(earliest)?],
            |row| {
                Ok(ListenRow {
                    track: row.get(0)?,
                    started_at_ms: row.get(1)?,
                    heard_ms: row.get(2)?,
                    length_ms: row.get(3)?,
                    ending: row.get(4)?,
                })
            },
        )?;

        rows.map(|row| Listen::try_from(row?).map_err(CacheError::from))
            .collect()
    }

    /// # Errors
    ///
    /// Returns [`CacheError`] when the delete fails.
    #[tracing::instrument(skip_all, fields(server_id = %server))]
    pub fn prune_listens(&self, server: &ServerId, earliest: SystemTime) -> Result<(), CacheError> {
        self.connection.execute(
            DELETE_OLD_LISTENS,
            rusqlite::params![server.as_ref(), since_epoch(earliest)?],
        )?;

        Ok(())
    }

    /// # Errors
    ///
    /// Returns [`CacheError`] when the delete fails.
    #[tracing::instrument(skip_all, fields(server_id = %server))]
    pub fn clear_listens(&self, server: &ServerId) -> Result<(), CacheError> {
        self.connection.execute(DELETE_LISTENS, [server.as_ref()])?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use loom_domain::{CredentialKind, Listen, ListenEnd, Server, ServerUrl, TrackId};
    use rusqlite::Connection;

    use super::Database;
    use crate::migration::{MIGRATIONS, migrate};
    use crate::test_support::TemporaryDatabase;

    const URL: &str = "https://music.example.com";
    const OTHER_URL: &str = "http://localhost:4040";
    const USERNAME: &str = "alice";
    const FIRST_START_MS: u64 = 1_765_000_000_123;
    const SCHEMA_BEFORE_LISTENS: usize = 16;
    const HOUR: Duration = Duration::from_secs(3600);

    fn server(database: &Database, url: &str) -> Result<Server, Box<dyn Error>> {
        Ok(database.add_server(
            &ServerUrl::try_from(url)?,
            USERNAME,
            CredentialKind::Password,
        )?)
    }

    fn start() -> SystemTime {
        UNIX_EPOCH + Duration::from_millis(FIRST_START_MS)
    }

    fn listen(track: &str, after: Duration, end: ListenEnd) -> Result<Listen, Box<dyn Error>> {
        Ok(Listen {
            track: TrackId::try_from(track)?,
            started_at: start() + after,
            heard: Duration::from_millis(61_500),
            length: Some(Duration::from_secs(180)),
            end,
        })
    }

    fn history() -> Result<Vec<Listen>, Box<dyn Error>> {
        Ok(vec![
            listen("track-a", Duration::ZERO, ListenEnd::Finished)?,
            listen("track-b", HOUR, ListenEnd::Skipped)?,
            Listen {
                length: None,
                ..listen("track-c", HOUR * 2, ListenEnd::Other)?
            },
        ])
    }

    fn keep_all(
        database: &Database,
        server: &Server,
        listens: &[Listen],
    ) -> Result<(), Box<dyn Error>> {
        for listen in listens {
            database.keep_listen(&server.id, listen)?;
        }
        Ok(())
    }

    #[test]
    fn reads_back_every_kept_listen_oldest_first() -> Result<(), Box<dyn Error>> {
        let database = Database::open_in_memory()?;
        let server = server(&database, URL)?;
        let kept = history()?;

        for listen in kept.iter().rev() {
            database.keep_listen(&server.id, listen)?;
        }

        assert_eq!(database.listens_since(&server.id, UNIX_EPOCH)?, kept);
        Ok(())
    }

    #[test]
    fn reads_only_the_recent_window() -> Result<(), Box<dyn Error>> {
        let database = Database::open_in_memory()?;
        let server = server(&database, URL)?;
        let kept = history()?;
        keep_all(&database, &server, &kept)?;

        assert_eq!(
            database.listens_since(&server.id, start() + HOUR)?,
            kept[1..]
        );
        Ok(())
    }

    #[test]
    fn each_server_keeps_its_own_history() -> Result<(), Box<dyn Error>> {
        let database = Database::open_in_memory()?;
        let first = server(&database, URL)?;
        let second = server(&database, OTHER_URL)?;
        keep_all(&database, &first, &history()?)?;

        assert_eq!(database.listens_since(&second.id, UNIX_EPOCH)?, []);
        Ok(())
    }

    #[test]
    fn pruning_drops_only_the_old_listens_of_that_server() -> Result<(), Box<dyn Error>> {
        let database = Database::open_in_memory()?;
        let first = server(&database, URL)?;
        let second = server(&database, OTHER_URL)?;
        let kept = history()?;
        keep_all(&database, &first, &kept)?;
        keep_all(&database, &second, &kept)?;

        database.prune_listens(&first.id, start() + HOUR * 2)?;

        assert_eq!(database.listens_since(&first.id, UNIX_EPOCH)?, kept[2..]);
        assert_eq!(database.listens_since(&second.id, UNIX_EPOCH)?, kept);
        Ok(())
    }

    #[test]
    fn clearing_drops_every_listen_of_that_server_only() -> Result<(), Box<dyn Error>> {
        let database = Database::open_in_memory()?;
        let first = server(&database, URL)?;
        let second = server(&database, OTHER_URL)?;
        let kept = history()?;
        keep_all(&database, &first, &kept)?;
        keep_all(&database, &second, &kept)?;

        database.clear_listens(&first.id)?;

        assert_eq!(database.listens_since(&first.id, UNIX_EPOCH)?, []);
        assert_eq!(database.listens_since(&second.id, UNIX_EPOCH)?, kept);
        Ok(())
    }

    #[test]
    fn forgetting_a_server_drops_its_history() -> Result<(), Box<dyn Error>> {
        let database = Database::open_in_memory()?;
        let server = server(&database, URL)?;
        keep_all(&database, &server, &history()?)?;

        database.remove_server(&server.id)?;

        assert_eq!(database.listens_since(&server.id, UNIX_EPOCH)?, []);
        Ok(())
    }

    #[test]
    fn an_existing_database_gains_the_history_and_keeps_its_servers() -> Result<(), Box<dyn Error>>
    {
        let temporary = TemporaryDatabase::new();
        {
            let mut connection = Connection::open(&temporary.path)?;
            migrate(&mut connection, &MIGRATIONS[..SCHEMA_BEFORE_LISTENS])?;
            connection.execute(
                "INSERT INTO servers (id, url, username) VALUES ('server-1', ?1, ?2)",
                [URL, USERNAME],
            )?;
        }

        let database = Database::open(&temporary.path)?;
        let servers = database.servers()?;
        let server = servers.first().ok_or("the saved server")?;
        keep_all(&database, server, &history()?)?;

        assert_eq!(database.listens_since(&server.id, UNIX_EPOCH)?, history()?);
        Ok(())
    }
}
