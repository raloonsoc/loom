use std::path::Path;

use rusqlite::Connection;

use crate::error::CacheError;
use crate::migration::{MIGRATIONS, migrate};

const ENABLE_FOREIGN_KEYS: &str = "PRAGMA foreign_keys = ON";

pub struct Database {
    pub(crate) connection: Connection,
}

impl Database {
    /// # Errors
    ///
    /// Returns [`CacheError`] when the database cannot be opened, was written by
    /// a newer schema, or a migration fails.
    #[tracing::instrument(skip_all)]
    pub fn open(path: &Path) -> Result<Self, CacheError> {
        Self::prepare(Connection::open(path).map_err(without_path)?)
    }

    /// # Errors
    ///
    /// Returns [`CacheError`] when the in-memory database cannot be opened or a
    /// migration fails.
    #[tracing::instrument(skip_all)]
    pub fn open_in_memory() -> Result<Self, CacheError> {
        Self::prepare(Connection::open_in_memory()?)
    }

    fn prepare(mut connection: Connection) -> Result<Self, CacheError> {
        connection.execute_batch(ENABLE_FOREIGN_KEYS)?;
        migrate(&mut connection, MIGRATIONS)?;

        Ok(Self { connection })
    }
}

pub(crate) fn without_path(error: rusqlite::Error) -> rusqlite::Error {
    match error {
        rusqlite::Error::SqliteFailure(failure, _) => rusqlite::Error::SqliteFailure(failure, None),
        error => error,
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use rusqlite::Connection;

    use super::Database;
    use crate::error::CacheError;
    use crate::migration::MIGRATIONS;
    use crate::test_support::{TemporaryDatabase, TemporaryDirectory};

    const CREATE_SENTINEL: &str = "CREATE TABLE sentinel (value TEXT NOT NULL); INSERT INTO sentinel (value) VALUES ('intact')";
    const NEWER_VERSION: u32 = 99;

    #[test]
    fn enables_foreign_keys_and_migrates_a_fresh_database() -> Result<(), Box<dyn Error>> {
        let database = Database::open_in_memory()?;
        let foreign_keys: bool =
            database
                .connection
                .pragma_query_value(None, "foreign_keys", |row| row.get(0))?;
        let version: u32 = database
            .connection
            .pragma_query_value(None, "user_version", |row| row.get(0))?;
        let supported = u32::try_from(MIGRATIONS.len())?;

        assert!(foreign_keys);
        assert_eq!(version, supported);

        Ok(())
    }

    #[test]
    fn a_database_that_cannot_be_opened_does_not_reveal_its_path() -> Result<(), Box<dyn Error>> {
        let folder = TemporaryDirectory::new();
        std::fs::create_dir_all(&folder.path)?;

        let error = Database::open(&folder.path)
            .err()
            .ok_or("a folder was opened as a database")?;

        let path = folder.path.display().to_string();
        assert!(!format!("{error:?}").contains(&path));
        assert!(
            error
                .source()
                .is_some_and(|cause| !cause.to_string().contains(&path))
        );

        Ok(())
    }

    #[test]
    fn refuses_to_open_a_database_from_a_newer_schema_without_modifying_it()
    -> Result<(), Box<dyn Error>> {
        let temporary = TemporaryDatabase::new();
        {
            let connection = Connection::open(&temporary.path)?;
            connection.execute_batch(CREATE_SENTINEL)?;
            connection.pragma_update(None, "user_version", NEWER_VERSION)?;
        }
        let supported = u32::try_from(MIGRATIONS.len())?;

        let result = Database::open(&temporary.path);

        assert!(matches!(
            result,
            Err(CacheError::NewerSchema { found, supported: applied })
                if found == NEWER_VERSION && applied == supported
        ));
        let connection = Connection::open(&temporary.path)?;
        let version: u32 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
        let sentinel: String =
            connection.query_row("SELECT value FROM sentinel", [], |row| row.get(0))?;

        assert_eq!(version, NEWER_VERSION);
        assert_eq!(sentinel, "intact");

        Ok(())
    }
}
