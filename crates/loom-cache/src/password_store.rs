use std::path::PathBuf;

use loom_domain::{CredentialKind, Credentials, Server, ServerId};

use crate::data_scope::DataScope;
use crate::error::CacheError;

mod file_backend;
mod keyring_backend;
mod platform;

use file_backend::FileBackend;

pub(crate) trait SecretBackend: Send + Sync {
    fn set(&self, account: &str, secret: &str) -> Result<(), CredentialStoreError>;
    fn get(&self, account: &str) -> Result<Option<String>, CredentialStoreError>;
    fn delete(&self, account: &str) -> Result<(), CredentialStoreError>;
}

#[derive(Debug, thiserror::Error)]
pub enum CredentialStoreError {
    #[error("credential storage is unavailable")]
    Unavailable,
    #[error("credential storage I/O failed")]
    Io(#[source] std::io::Error),
    #[error("credential storage operation failed")]
    Keyring,
    #[error("credential account name is not supported")]
    InvalidAccount,
    #[error("credential is too long for the keychain")]
    SecretTooLong,
    #[error("credential could not be verified after writing it")]
    Unverified,
}

pub struct PasswordStore {
    primary: Box<dyn SecretBackend>,
    fallback: Box<dyn SecretBackend>,
}

impl PasswordStore {
    #[must_use]
    pub fn new(scope: DataScope, fallback_directory: PathBuf) -> Self {
        Self::with_backends(
            platform::backend(scope),
            FileBackend::new(fallback_directory),
        )
    }

    #[must_use]
    pub(crate) fn with_backends(
        primary: impl SecretBackend + 'static,
        fallback: impl SecretBackend + 'static,
    ) -> Self {
        Self {
            primary: Box::new(primary),
            fallback: Box::new(fallback),
        }
    }

    /// # Errors
    ///
    /// Returns [`CacheError::CredentialStore`] when neither the OS keyring nor
    /// the fallback store can persist the credentials.
    #[tracing::instrument(skip_all, fields(server_id = %server))]
    pub fn save(&self, server: &ServerId, credentials: &Credentials) -> Result<(), CacheError> {
        let account = server.as_ref();

        match self.primary.set(account, credentials.expose_secret()) {
            Ok(()) => Ok(()),
            Err(CredentialStoreError::Unavailable) => {
                warn_fallback(server);
                self.fallback.set(account, credentials.expose_secret())?;
                Ok(())
            }
            Err(error) => Err(error.into()),
        }
    }

    /// # Errors
    ///
    /// Returns [`CacheError::CredentialStore`] when the OS keyring and the
    /// fallback store both fail unexpectedly.
    #[tracing::instrument(skip_all, fields(server_id = %server.id))]
    pub fn load(&self, server: &Server) -> Result<Option<Credentials>, CacheError> {
        match self.primary.get(server.id.as_ref()) {
            Ok(Some(secret)) => Ok(Some(credentials_from(server, secret))),
            Ok(None) => Ok(self.load_fallback(server)?),
            Err(CredentialStoreError::Unavailable) => {
                warn_fallback(&server.id);
                Ok(self.load_fallback(server)?)
            }
            Err(error) => Err(error.into()),
        }
    }

    /// # Errors
    ///
    /// Returns [`CacheError::CredentialStore`] when a store fails unexpectedly
    /// while removing the credentials.
    #[tracing::instrument(skip_all, fields(server_id = %server))]
    pub fn delete(&self, server: &ServerId) -> Result<(), CacheError> {
        let primary_result = match self.primary.delete(server.as_ref()) {
            Ok(()) => Ok(()),
            Err(CredentialStoreError::Unavailable) => {
                warn_fallback(server);
                Ok(())
            }
            Err(error) => Err(error),
        };
        let fallback_result = self.fallback.delete(server.as_ref());

        primary_result?;
        fallback_result?;

        Ok(())
    }

    fn load_fallback(&self, server: &Server) -> Result<Option<Credentials>, CredentialStoreError> {
        self.fallback
            .get(server.id.as_ref())
            .map(|secret| secret.map(|secret| credentials_from(server, secret)))
    }
}

fn credentials_from(server: &Server, secret: String) -> Credentials {
    match server.credential_kind {
        CredentialKind::Password => Credentials::new(server.username.clone(), secret),
        CredentialKind::ApiKey => Credentials::api_key(secret),
    }
}

fn warn_fallback(server: &ServerId) {
    tracing::warn!(
        server_id = %server,
        "credential store is unavailable; using the config folder fallback"
    );
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::sync::{Arc, Mutex};

    use loom_domain::{CredentialKind, Credentials, Server, ServerId, ServerUrl};

    use super::{CredentialStoreError, PasswordStore, SecretBackend};
    use crate::error::CacheError;
    use crate::password_store::file_backend::FileBackend;
    use crate::test_support::{
        MemoryBackend, TemporaryDirectory, UnavailableBackend, WarningSubscriber, recorded_warnings,
    };

    const URL: &str = "https://music.example.com";
    const USERNAME: &str = "alice";
    const OTHER_USERNAME: &str = "bob";
    const PASSWORD: &str = "s3cr3t";
    const API_KEY: &str = "nd-9f8e7d6c5b4a";
    const FALLBACK_MESSAGE_FRAGMENT: &str = "fallback";
    const IO_MESSAGE: &str = "io failure";
    #[cfg(unix)]
    const PRIVATE_FILE_MODE: u32 = 0o600;

    fn server() -> Result<Server, Box<dyn Error>> {
        Ok(Server {
            id: ServerId::try_from("server-1")?,
            url: ServerUrl::try_from(URL)?,
            username: USERNAME.to_owned(),
            credential_kind: CredentialKind::Password,
            music_folder: None,
        })
    }

    fn credentials() -> Credentials {
        Credentials::new(USERNAME, PASSWORD)
    }

    #[test]
    fn save_then_load_round_trips_through_the_keyring_backend() -> Result<(), Box<dyn Error>> {
        let keyring = MemoryBackend::new();
        let directory = TemporaryDirectory::new();
        let fallback = FileBackend::new(directory.path.clone());
        let store = PasswordStore::with_backends(keyring.clone(), fallback);
        let server = server()?;
        let credentials = credentials();

        store.save(&server.id, &credentials)?;

        assert!(keyring.contains(server.id.as_ref()));
        assert!(std::fs::read_dir(&directory.path)?.next().is_none());
        assert_eq!(store.load(&server)?, Some(credentials));

        Ok(())
    }

    #[test]
    fn uses_the_fallback_when_the_credential_store_is_unavailable() -> Result<(), Box<dyn Error>> {
        let directory = TemporaryDirectory::new();
        let fallback = FileBackend::new(directory.path.clone());
        let store = PasswordStore::with_backends(UnavailableBackend, fallback);
        let server = server()?;
        let credentials = credentials();
        let warnings = Arc::new(Mutex::new(Vec::new()));

        tracing::subscriber::with_default(WarningSubscriber::new(Arc::clone(&warnings)), || {
            store.save(&server.id, &credentials)
        })?;

        let path = directory.path.join(server.id.as_ref());
        assert_eq!(std::fs::read_to_string(&path)?, PASSWORD);
        assert!(
            recorded_warnings(&warnings)
                .iter()
                .any(|warning| warning.contains(FALLBACK_MESSAGE_FRAGMENT))
        );
        assert_eq!(store.load(&server)?, Some(credentials));

        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn fallback_file_is_private_to_the_owner() -> Result<(), Box<dyn Error>> {
        use std::os::unix::fs::PermissionsExt;

        let directory = TemporaryDirectory::new();
        let fallback = FileBackend::new(directory.path.clone());
        let store = PasswordStore::with_backends(UnavailableBackend, fallback);
        let server = server()?;

        store.save(&server.id, &credentials())?;

        let path = directory.path.join(server.id.as_ref());
        let mode = std::fs::metadata(path)?.permissions().mode() & 0o777;

        assert_eq!(mode, PRIVATE_FILE_MODE);

        Ok(())
    }

    #[test]
    fn loads_from_the_fallback_when_the_credential_store_has_no_entry() -> Result<(), Box<dyn Error>>
    {
        let keyring = MemoryBackend::new();
        let directory = TemporaryDirectory::new();
        let fallback = FileBackend::new(directory.path.clone());
        let store = PasswordStore::with_backends(keyring, fallback.clone());
        let server = server()?;
        let credentials = credentials();
        fallback.set(server.id.as_ref(), PASSWORD)?;

        assert_eq!(store.load(&server)?, Some(credentials));

        Ok(())
    }

    #[test]
    fn delete_removes_the_credential_from_both_backends() -> Result<(), Box<dyn Error>> {
        let keyring = MemoryBackend::new();
        let directory = TemporaryDirectory::new();
        let fallback = FileBackend::new(directory.path.clone());
        let store = PasswordStore::with_backends(keyring.clone(), fallback.clone());
        let server = server()?;
        keyring.set(server.id.as_ref(), PASSWORD)?;
        fallback.set(server.id.as_ref(), PASSWORD)?;

        store.delete(&server.id)?;
        store.delete(&server.id)?;

        assert!(!keyring.contains(server.id.as_ref()));
        assert_eq!(fallback.get(server.id.as_ref())?, None);
        assert_eq!(store.load(&server)?, None);

        Ok(())
    }

    #[test]
    fn delete_removes_the_fallback_when_the_credential_store_is_unavailable()
    -> Result<(), Box<dyn Error>> {
        let directory = TemporaryDirectory::new();
        let fallback = FileBackend::new(directory.path.clone());
        let store = PasswordStore::with_backends(UnavailableBackend, fallback.clone());
        let server = server()?;

        store.save(&server.id, &credentials())?;
        store.delete(&server.id)?;

        assert_eq!(fallback.get(server.id.as_ref())?, None);

        Ok(())
    }

    #[test]
    fn deleted_credentials_are_not_loaded() -> Result<(), Box<dyn Error>> {
        let keyring = MemoryBackend::new();
        let directory = TemporaryDirectory::new();
        let fallback = FileBackend::new(directory.path.clone());
        let store = PasswordStore::with_backends(keyring, fallback);
        let server = server()?;

        store.save(&server.id, &credentials())?;
        store.delete(&server.id)?;

        assert_eq!(store.load(&server)?, None);

        Ok(())
    }

    #[test]
    fn credential_errors_do_not_leak_credentials() {
        let errors = [
            CacheError::CredentialStore(CredentialStoreError::Unavailable),
            CacheError::CredentialStore(CredentialStoreError::Io(std::io::Error::other(
                IO_MESSAGE,
            ))),
            CacheError::CredentialStore(CredentialStoreError::Keyring),
        ];
        let backend_errors = [
            CredentialStoreError::Unavailable,
            CredentialStoreError::Io(std::io::Error::other(IO_MESSAGE)),
            CredentialStoreError::Keyring,
        ];

        for error in errors {
            assert!(!format!("{error:?}").contains(PASSWORD));
            assert!(!error.to_string().contains(PASSWORD));
            assert!(!format!("{error:?}").contains(USERNAME));
            assert!(!error.to_string().contains(USERNAME));
        }

        for error in backend_errors {
            assert!(!format!("{error:?}").contains(PASSWORD));
            assert!(!error.to_string().contains(PASSWORD));
            assert!(!format!("{error:?}").contains(USERNAME));
            assert!(!error.to_string().contains(USERNAME));
        }
    }

    #[test]
    fn credential_store_errors_preserve_the_io_source() {
        let error = CredentialStoreError::Io(std::io::Error::other(IO_MESSAGE));

        assert!(error.source().is_some());
    }

    #[test]
    fn load_uses_the_server_username() -> Result<(), Box<dyn Error>> {
        let keyring = MemoryBackend::new();
        let directory = TemporaryDirectory::new();
        let fallback = FileBackend::new(directory.path.clone());
        let store = PasswordStore::with_backends(keyring, fallback);
        let server = server()?;

        store.save(&server.id, &Credentials::new(OTHER_USERNAME, PASSWORD))?;

        assert_eq!(
            store.load(&server)?,
            Some(Credentials::new(USERNAME, PASSWORD))
        );

        Ok(())
    }

    #[test]
    fn loads_an_api_key_for_a_server_that_signs_in_with_one() -> Result<(), Box<dyn Error>> {
        let keyring = MemoryBackend::new();
        let directory = TemporaryDirectory::new();
        let store =
            PasswordStore::with_backends(keyring.clone(), FileBackend::new(directory.path.clone()));
        let server = Server {
            credential_kind: CredentialKind::ApiKey,
            ..server()?
        };
        let credentials = Credentials::api_key(API_KEY);

        store.save(&server.id, &credentials)?;

        assert!(keyring.contains(server.id.as_ref()));
        assert_eq!(store.load(&server)?, Some(credentials));

        Ok(())
    }
}
