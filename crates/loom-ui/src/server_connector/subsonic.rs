use std::sync::{Arc, Mutex, PoisonError};

use loom_cache::{CacheError, Database, PasswordStore};
use loom_domain::{Credentials, Server, ServerUrl};
use loom_subsonic::SubsonicClient;

use super::{ConnectError, ServerConnector, Session};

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
    fn connect(&self, url: ServerUrl, credentials: Credentials) -> Result<Session, ConnectError> {
        let client = open_client(url.clone(), credentials.clone())?;

        let server = self.save(&url, &credentials).map_err(|error| {
            tracing::error!(%error, "could not save the connected server");
            ConnectError::NotSaved
        })?;

        tracing::info!(server_id = %server.id, "server connected and saved");
        Ok(Session {
            server,
            library: Arc::new(client),
        })
    }

    #[tracing::instrument(skip_all, fields(server_id = %server.id))]
    fn resume(&self, server: Server) -> Result<Session, ConnectError> {
        let credentials = self
            .passwords
            .load(&server)
            .map_err(|error| {
                tracing::error!(%error, "could not read the saved password");
                ConnectError::PasswordMissing
            })?
            .ok_or(ConnectError::PasswordMissing)?;
        let client = open_client(server.url.clone(), credentials)?;

        tracing::info!("saved server connected");
        Ok(Session {
            server,
            library: Arc::new(client),
        })
    }
}

fn open_client(url: ServerUrl, credentials: Credentials) -> Result<SubsonicClient, ConnectError> {
    SubsonicClient::connect(url, credentials).map_err(|error| {
        tracing::warn!(%error, "server connection failed");
        ConnectError::from(error)
    })
}
