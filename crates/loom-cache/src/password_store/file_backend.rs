use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

use super::{CredentialStoreError, SecretBackend};

mod permissions;

#[derive(Clone)]
pub(crate) struct FileBackend {
    directory: PathBuf,
}

impl FileBackend {
    #[must_use]
    pub(crate) fn new(directory: PathBuf) -> Self {
        Self { directory }
    }

    fn path(&self, account: &str) -> PathBuf {
        self.directory.join(account)
    }
}

impl SecretBackend for FileBackend {
    fn set(&self, account: &str, secret: &str) -> Result<(), CredentialStoreError> {
        fs::create_dir_all(&self.directory).map_err(CredentialStoreError::Io)?;
        permissions::write_private_file(&self.path(account), secret)
            .map_err(CredentialStoreError::Io)
    }

    fn get(&self, account: &str) -> Result<Option<String>, CredentialStoreError> {
        match fs::read_to_string(self.path(account)) {
            Ok(secret) => Ok(Some(secret)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(CredentialStoreError::Io(error)),
        }
    }

    fn delete(&self, account: &str) -> Result<(), CredentialStoreError> {
        match fs::remove_file(self.path(account)) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
            Err(error) => Err(CredentialStoreError::Io(error)),
        }
    }
}
