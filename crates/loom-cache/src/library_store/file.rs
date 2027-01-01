use std::path::Path;
use std::{fs, io};

use rusqlite::{Connection, ErrorCode};

use crate::database::without_path;
use crate::error::CacheError;

const SCHEMA: &str = include_str!("schema.sql");
const SCHEMA_VERSION: i64 = 1;
const NEW_FILE_VERSION: i64 = 0;
pub(super) const VERSION_PRAGMA: &str = "user_version";
const ENABLE_FOREIGN_KEYS: &str = "PRAGMA foreign_keys = ON";
const JOURNAL_SUFFIX: &str = "-journal";

pub(super) fn open_file(path: &Path) -> Result<Connection, CacheError> {
    prepare(Connection::open(path).map_err(without_path)?)
}

pub(super) fn prepare(mut connection: Connection) -> Result<Connection, CacheError> {
    connection.execute_batch(ENABLE_FOREIGN_KEYS)?;
    match connection.pragma_query_value(None, VERSION_PRAGMA, |row| row.get(0))? {
        SCHEMA_VERSION => {}
        NEW_FILE_VERSION => {
            let transaction = connection.transaction()?;
            transaction.execute_batch(SCHEMA)?;
            transaction.pragma_update(None, VERSION_PRAGMA, SCHEMA_VERSION)?;
            transaction.commit()?;
        }
        _ => return Err(CacheError::OtherLibraryCopy),
    }
    Ok(connection)
}

pub(super) fn remove_file(path: &Path) -> Result<(), CacheError> {
    let mut journal = path.as_os_str().to_owned();
    journal.push(JOURNAL_SUFFIX);
    for file in [path, Path::new(&journal)] {
        match fs::remove_file(file) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                return Err(CacheError::LibraryCopy(error));
            }
            Ok(()) | Err(_) => {}
        }
    }
    Ok(())
}

pub(super) fn is_damaged(error: &CacheError) -> bool {
    matches!(
        error,
        CacheError::Sqlite(rusqlite::Error::SqliteFailure(failure, _))
            if matches!(failure.code, ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase)
    )
}
