use super::{CredentialStoreError, SecretBackend};

pub(crate) const SERVICE: &str = "loom";

pub(crate) struct KeyringBackend {
    service: String,
}

impl KeyringBackend {
    #[must_use]
    pub(crate) fn new(service: impl Into<String>) -> Self {
        Self {
            service: service.into(),
        }
    }

    fn entry(&self, account: &str) -> Result<keyring::Entry, CredentialStoreError> {
        keyring::Entry::new(&self.service, account).map_err(|error| map_error(&error))
    }
}

impl SecretBackend for KeyringBackend {
    fn set(&self, account: &str, secret: &str) -> Result<(), CredentialStoreError> {
        self.entry(account)?
            .set_password(secret)
            .map_err(|error| map_error(&error))
    }

    fn get(&self, account: &str) -> Result<Option<String>, CredentialStoreError> {
        match self.entry(account)?.get_password() {
            Ok(secret) => Ok(Some(secret)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(map_error(&error)),
        }
    }

    fn delete(&self, account: &str) -> Result<(), CredentialStoreError> {
        match self.entry(account)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(map_error(&error)),
        }
    }
}

fn map_error(error: &keyring::Error) -> CredentialStoreError {
    match error {
        keyring::Error::NoDefaultStore
        | keyring::Error::NoStorageAccess(_)
        | keyring::Error::PlatformFailure(_) => CredentialStoreError::Unavailable,
        _ => CredentialStoreError::Keyring,
    }
}
