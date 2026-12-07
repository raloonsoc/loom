use loom_domain::{CredentialKind, MusicFolderId, Server, ServerId, ServerUrl};

use crate::database::Database;
use crate::error::{CacheError, InvalidRow};

const SERVER_ID_BYTES: i64 = 16;
const INSERT_SERVER: &str = "INSERT INTO servers (id, url, username, credential_kind) \
     VALUES (lower(hex(randomblob(?1))), ?2, ?3, ?4) RETURNING id";
const SELECT_SERVERS: &str =
    "SELECT id, url, username, credential_kind, music_folder FROM servers ORDER BY rowid";
const UPDATE_MUSIC_FOLDER: &str = "UPDATE servers SET music_folder = ?2 WHERE id = ?1";
const DELETE_SERVER: &str = "DELETE FROM servers WHERE id = ?1";

struct ServerRow {
    id: String,
    url: String,
    username: String,
    credential_kind: String,
    music_folder: Option<String>,
}

impl TryFrom<ServerRow> for Server {
    type Error = InvalidRow;

    fn try_from(row: ServerRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: ServerId::try_from(row.id)?,
            url: ServerUrl::try_from(row.url)?,
            username: row.username,
            credential_kind: row.credential_kind.parse()?,
            music_folder: row.music_folder.map(MusicFolderId::try_from).transpose()?,
        })
    }
}

impl Database {
    /// # Errors
    ///
    /// Returns [`CacheError`] when the insert fails or the generated identifier
    /// is invalid.
    #[tracing::instrument(skip_all)]
    pub fn add_server(
        &self,
        url: &ServerUrl,
        username: &str,
        credential_kind: CredentialKind,
    ) -> Result<Server, CacheError> {
        let id: String = self.connection.query_row(
            INSERT_SERVER,
            rusqlite::params![
                SERVER_ID_BYTES,
                url.as_str(),
                username,
                credential_kind.to_string()
            ],
            |row| row.get(0),
        )?;

        Ok(Server {
            id: ServerId::try_from(id).map_err(InvalidRow::from)?,
            url: url.clone(),
            username: username.to_owned(),
            credential_kind,
            music_folder: None,
        })
    }

    /// # Errors
    ///
    /// Returns [`CacheError`] when the query fails or a stored row contains
    /// values that fail domain validation.
    #[tracing::instrument(skip_all)]
    pub fn servers(&self) -> Result<Vec<Server>, CacheError> {
        let mut statement = self.connection.prepare(SELECT_SERVERS)?;
        let rows = statement.query_map([], |row| {
            Ok(ServerRow {
                id: row.get(0)?,
                url: row.get(1)?,
                username: row.get(2)?,
                credential_kind: row.get(3)?,
                music_folder: row.get(4)?,
            })
        })?;

        rows.map(|row| Server::try_from(row?).map_err(CacheError::from))
            .collect()
    }

    /// # Errors
    ///
    /// Returns [`CacheError`] when the write fails.
    #[tracing::instrument(skip_all, fields(server_id = %server))]
    pub fn save_music_folder(
        &self,
        server: &ServerId,
        folder: Option<&MusicFolderId>,
    ) -> Result<(), CacheError> {
        self.connection.execute(
            UPDATE_MUSIC_FOLDER,
            rusqlite::params![server.as_ref(), folder.map(AsRef::<str>::as_ref)],
        )?;

        Ok(())
    }

    /// # Errors
    ///
    /// Returns [`CacheError`] when the delete fails.
    #[tracing::instrument(skip_all, fields(server_id = %id))]
    pub fn remove_server(&self, id: &ServerId) -> Result<(), CacheError> {
        self.connection.execute(DELETE_SERVER, [id.as_ref()])?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use super::Database;
    use crate::error::CacheError;
    use crate::test_support::TemporaryDatabase;
    use loom_domain::{CredentialKind, MusicFolderId, Server, ServerUrl};

    const URL: &str = "https://music.example.com";
    const USERNAME: &str = "alice";
    const AUDIOBOOKS: &str = "2";
    const OTHER_URL: &str = "http://localhost:4040";
    const OTHER_USERNAME: &str = "bob";
    const INVALID_URL: &str = "ftp://example.com";
    const INSERT_INVALID_URL: &str =
        "INSERT INTO servers (id, url, username) VALUES ('server-1', ?1, 'alice')";
    const INSERT_UNKNOWN_KIND: &str = "INSERT INTO servers (id, url, username, credential_kind) \
         VALUES ('server-1', 'https://music.example.com', 'alice', 'ldap')";

    fn url(value: &str) -> Result<ServerUrl, Box<dyn Error>> {
        Ok(ServerUrl::try_from(value)?)
    }

    #[test]
    fn adds_lists_and_removes_servers() -> Result<(), Box<dyn Error>> {
        let database = Database::open_in_memory()?;

        let added = database.add_server(&url(URL)?, USERNAME, CredentialKind::Password)?;

        assert_ne!(added.id.as_ref(), "");
        assert_eq!(added.url.as_str(), URL);
        assert_eq!(added.username, USERNAME);
        assert_eq!(database.servers()?, vec![added.clone()]);

        database.remove_server(&added.id)?;

        assert_eq!(database.servers()?.len(), 0);

        Ok(())
    }

    #[test]
    fn lists_servers_in_insertion_order() -> Result<(), Box<dyn Error>> {
        let database = Database::open_in_memory()?;

        let first = database.add_server(&url(URL)?, USERNAME, CredentialKind::Password)?;
        let second =
            database.add_server(&url(OTHER_URL)?, OTHER_USERNAME, CredentialKind::ApiKey)?;

        assert_eq!(database.servers()?, vec![first, second]);

        Ok(())
    }

    #[test]
    fn keeps_servers_across_reopening_a_file_database() -> Result<(), Box<dyn Error>> {
        let temporary = TemporaryDatabase::new();
        let added = {
            let database = Database::open(&temporary.path)?;
            database.add_server(&url(URL)?, USERNAME, CredentialKind::Password)?
        };

        let reopened = Database::open(&temporary.path)?;

        assert_eq!(reopened.servers()?, vec![added]);

        Ok(())
    }

    #[test]
    fn keeps_the_credential_kind_of_each_server() -> Result<(), Box<dyn Error>> {
        let database = Database::open_in_memory()?;

        database.add_server(&url(URL)?, USERNAME, CredentialKind::Password)?;
        database.add_server(&url(OTHER_URL)?, OTHER_USERNAME, CredentialKind::ApiKey)?;

        let kinds: Vec<_> = database
            .servers()?
            .into_iter()
            .map(|server| server.credential_kind)
            .collect();
        assert_eq!(kinds, [CredentialKind::Password, CredentialKind::ApiKey]);

        Ok(())
    }

    #[test]
    fn treats_servers_saved_before_api_keys_as_password_logins() -> Result<(), Box<dyn Error>> {
        let database = Database::open_in_memory()?;
        database.connection.execute(INSERT_INVALID_URL, [URL])?;

        let kinds: Vec<_> = database
            .servers()?
            .into_iter()
            .map(|server| server.credential_kind)
            .collect();

        assert_eq!(kinds, [CredentialKind::Password]);

        Ok(())
    }

    #[test]
    fn a_chosen_music_folder_survives_reopening_the_database() -> Result<(), Box<dyn Error>> {
        let temporary = TemporaryDatabase::new();
        let audiobooks = MusicFolderId::try_from(AUDIOBOOKS)?;
        let added = {
            let database = Database::open(&temporary.path)?;
            let added = database.add_server(&url(URL)?, USERNAME, CredentialKind::Password)?;
            database.save_music_folder(&added.id, Some(&audiobooks))?;
            added
        };

        let reopened = Database::open(&temporary.path)?;

        assert_eq!(
            reopened.servers()?,
            vec![Server {
                music_folder: Some(audiobooks),
                ..added
            }]
        );

        Ok(())
    }

    #[test]
    fn choosing_all_folders_clears_the_saved_folder() -> Result<(), Box<dyn Error>> {
        let database = Database::open_in_memory()?;
        let added = database.add_server(&url(URL)?, USERNAME, CredentialKind::Password)?;
        database.save_music_folder(&added.id, Some(&MusicFolderId::try_from(AUDIOBOOKS)?))?;

        database.save_music_folder(&added.id, None)?;

        assert_eq!(database.servers()?, vec![added]);

        Ok(())
    }

    #[test]
    fn rejects_a_row_with_an_unknown_credential_kind() -> Result<(), Box<dyn Error>> {
        let database = Database::open_in_memory()?;
        database.connection.execute(INSERT_UNKNOWN_KIND, [])?;

        assert!(matches!(database.servers(), Err(CacheError::InvalidRow(_))));

        Ok(())
    }

    #[test]
    fn rejects_a_row_with_an_invalid_stored_url() -> Result<(), Box<dyn Error>> {
        let database = Database::open_in_memory()?;
        database
            .connection
            .execute(INSERT_INVALID_URL, [INVALID_URL])?;

        let result = database.servers();

        assert!(matches!(result, Err(CacheError::InvalidRow(_))));

        Ok(())
    }
}
