use rusqlite::Connection;

use crate::error::CacheError;

pub(crate) const MIGRATIONS: &[&str] = &[
    include_str!("migrations/0001_create_servers.sql"),
    include_str!("migrations/0002_create_settings.sql"),
    include_str!("migrations/0003_add_window_material.sql"),
    include_str!("migrations/0004_add_accent.sql"),
    include_str!("migrations/0005_add_motion.sql"),
    include_str!("migrations/0006_add_album_view.sql"),
    include_str!("migrations/0007_create_pending_scrobbles.sql"),
    include_str!("migrations/0008_add_stream_quality.sql"),
    include_str!("migrations/0009_add_normalization.sql"),
    include_str!("migrations/0010_add_credential_kind.sql"),
    include_str!("migrations/0011_create_cached_lyrics.sql"),
    include_str!("migrations/0012_create_output_device.sql"),
    include_str!("migrations/0013_drop_mica_material.sql"),
    include_str!("migrations/0014_add_music_folder.sql"),
    include_str!("migrations/0015_add_update_channel.sql"),
    include_str!("migrations/0016_add_spatial_audio.sql"),
    include_str!("migrations/0017_create_listens.sql"),
    include_str!("migrations/0018_add_history_recording.sql"),
    include_str!("migrations/0019_add_sidebar.sql"),
    include_str!("migrations/0020_add_contrast.sql"),
    include_str!("migrations/0021_add_now_playing_panel.sql"),
    include_str!("migrations/0022_add_crossfade.sql"),
];

const USER_VERSION_PRAGMA: &str = "user_version";

pub(crate) fn migrate(connection: &mut Connection, migrations: &[&str]) -> Result<(), CacheError> {
    let stored = read_user_version(connection)?;
    let supported = schema_version(migrations);
    if stored > supported {
        return Err(CacheError::NewerSchema {
            found: stored,
            supported,
        });
    }

    let pending_start = usize::try_from(stored).unwrap_or(migrations.len());
    let pending = migrations.get(pending_start..).unwrap_or_default();
    if pending.is_empty() {
        return Ok(());
    }

    let transaction = connection.transaction()?;
    for migration in pending {
        transaction.execute_batch(migration)?;
    }
    transaction.pragma_update(None, USER_VERSION_PRAGMA, i64::from(supported))?;
    transaction.commit()?;

    Ok(())
}

fn schema_version(migrations: &[&str]) -> u32 {
    u32::try_from(migrations.len()).unwrap_or(u32::MAX)
}

fn read_user_version(connection: &Connection) -> Result<u32, CacheError> {
    Ok(connection.pragma_query_value(None, USER_VERSION_PRAGMA, |row| row.get(0))?)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CREATE_ITEMS: &str = "CREATE TABLE items (name TEXT NOT NULL)";
    const ADD_NOTE_COLUMN: &str = "ALTER TABLE items ADD COLUMN note TEXT";
    const INSERT_ITEM: &str = "INSERT INTO items (name) VALUES (?1)";
    const SELECT_NAMES: &str = "SELECT name FROM items ORDER BY rowid";
    const CREATE_SENTINEL: &str = "CREATE TABLE sentinel (value TEXT NOT NULL); INSERT INTO sentinel (value) VALUES ('intact')";
    const BROKEN_MIGRATION: &str =
        "CREATE TABLE half (value TEXT NOT NULL); INSERT INTO missing_table VALUES (1)";
    const NEWER_VERSION: u32 = 7;
    const SUPPORTED_VERSION: u32 = 2;

    fn connection() -> Result<Connection, CacheError> {
        Ok(Connection::open_in_memory()?)
    }

    fn names(connection: &Connection) -> Result<Vec<String>, CacheError> {
        let mut statement = connection.prepare(SELECT_NAMES)?;
        let names = statement.query_map([], |row| row.get(0))?;

        names
            .collect::<Result<Vec<_>, _>>()
            .map_err(CacheError::from)
    }

    #[test]
    fn applies_only_the_pending_migration_and_keeps_existing_rows() -> Result<(), CacheError> {
        let mut connection = connection()?;
        migrate(&mut connection, &[CREATE_ITEMS])?;
        connection.execute(INSERT_ITEM, ["alpha"])?;

        migrate(&mut connection, &[CREATE_ITEMS, ADD_NOTE_COLUMN])?;

        assert_eq!(read_user_version(&connection)?, SUPPORTED_VERSION);
        assert_eq!(names(&connection)?, vec!["alpha".to_owned()]);
        let note: Option<String> =
            connection.query_row("SELECT note FROM items WHERE name = 'alpha'", [], |row| {
                row.get(0)
            })?;
        assert_eq!(note, None);

        Ok(())
    }

    #[test]
    fn refuses_a_database_from_a_newer_schema_without_modifying_it() -> Result<(), CacheError> {
        let mut connection = connection()?;
        migrate(&mut connection, &[CREATE_ITEMS])?;
        connection.pragma_update(None, USER_VERSION_PRAGMA, NEWER_VERSION)?;
        connection.execute_batch(CREATE_SENTINEL)?;

        let result = migrate(&mut connection, &[CREATE_ITEMS, ADD_NOTE_COLUMN]);

        assert!(matches!(
            result,
            Err(CacheError::NewerSchema { found, supported })
                if found == NEWER_VERSION && supported == SUPPORTED_VERSION
        ));
        assert_eq!(read_user_version(&connection)?, NEWER_VERSION);
        let sentinel: String =
            connection.query_row("SELECT value FROM sentinel", [], |row| row.get(0))?;
        assert_eq!(sentinel, "intact");
        let note_columns: u32 = connection.query_row(
            "SELECT COUNT(*) FROM pragma_table_info('items') WHERE name = 'note'",
            [],
            |row| row.get(0),
        )?;
        assert_eq!(note_columns, 0);

        Ok(())
    }

    #[test]
    fn rolls_back_the_whole_batch_when_a_migration_fails() -> Result<(), CacheError> {
        let mut connection = connection()?;
        migrate(&mut connection, &[CREATE_ITEMS])?;

        let result = migrate(&mut connection, &[CREATE_ITEMS, BROKEN_MIGRATION]);

        assert!(matches!(result, Err(CacheError::Sqlite(_))));
        assert_eq!(read_user_version(&connection)?, 1);
        let half_tables: u32 = connection.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'half'",
            [],
            |row| row.get(0),
        )?;
        assert_eq!(half_tables, 0);

        Ok(())
    }
}
