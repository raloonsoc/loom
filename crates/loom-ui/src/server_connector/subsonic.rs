use std::sync::{Mutex, PoisonError};

use loom_cache::{CacheError, Database, PasswordStore};
use loom_domain::{Credentials, Server, ServerUrl};
use loom_subsonic::SubsonicClient;

use super::{ConnectError, ServerConnector};

pub struct SubsonicConnector {
    database: Mutex<Database>,
    passwords: PasswordStore,
}

impl SubsonicConnector {
    #[must_use]
    pub fn new(database: Database, passwords: PasswordStore) -> Self {
        Self {
            database: Mutex::new(database),
            passwords,
        }
    }

    fn save(&self, url: &ServerUrl, credentials: &Credentials) -> Result<Server, CacheError> {
        let database = self.database.lock().unwrap_or_else(PoisonError::into_inner);
        let server = database.add_server(url, &credentials.username)?;

        if let Err(error) = self.passwords.save(&server.id, credentials) {
            database.remove_server(&server.id)?;
            return Err(error);
        }

        Ok(server)
    }
}

impl ServerConnector for SubsonicConnector {
    #[tracing::instrument(skip_all)]
    fn connect(&self, url: ServerUrl, credentials: Credentials) -> Result<Server, ConnectError> {
        SubsonicClient::connect(url.clone(), credentials.clone()).map_err(|error| {
            tracing::warn!(%error, "server connection test failed");
            ConnectError::from(error)
        })?;

        let server = self.save(&url, &credentials).map_err(|error| {
            tracing::error!(%error, "could not save the connected server");
            ConnectError::NotSaved
        })?;

        tracing::info!(server_id = %server.id, "server connected and saved");
        Ok(server)
    }
}
