use super::super::keyring_backend::{self, KeyringBackend};
use super::super::{CredentialStoreError, SecretBackend};
use crate::data_scope::DataScope;

mod encoding;
mod security_tool;

use security_tool::{CommandOutput, CommandRunner, SecurityTool};

const INSTALLED_SERVICE: &str = "io.github.raloonsoc.loom";
const DEVELOPMENT_SERVICE: &str = "io.github.raloonsoc.loom.dev";
const EXIT_SUCCESS: i32 = 0;
const EXIT_ITEM_NOT_FOUND: i32 = 44;
const SAFE_ACCOUNT_PUNCTUATION: [char; 3] = ['-', '_', '.'];

pub(crate) struct SecurityToolBackend {
    runner: Box<dyn CommandRunner>,
    service: String,
    legacy_service: String,
    legacy: Box<dyn SecretBackend>,
}

impl SecurityToolBackend {
    #[must_use]
    pub(crate) fn system(scope: DataScope) -> Self {
        Self::scoped(
            scope,
            SecurityTool,
            KeyringBackend::new(keyring_backend::service(scope)),
        )
    }

    fn scoped(
        scope: DataScope,
        runner: impl CommandRunner + 'static,
        legacy: impl SecretBackend + 'static,
    ) -> Self {
        Self::new(
            runner,
            service(scope),
            keyring_backend::service(scope),
            legacy,
        )
    }

    fn new(
        runner: impl CommandRunner + 'static,
        service: impl Into<String>,
        legacy_service: impl Into<String>,
        legacy: impl SecretBackend + 'static,
    ) -> Self {
        Self {
            runner: Box::new(runner),
            service: service.into(),
            legacy_service: legacy_service.into(),
            legacy: Box::new(legacy),
        }
    }

    fn run(
        &self,
        arguments: &[&str],
        input: Option<&str>,
    ) -> Result<CommandOutput, CredentialStoreError> {
        self.runner.run(arguments, input).map_err(|error| {
            tracing::warn!(%error, "could not run the macOS security tool");
            CredentialStoreError::Unavailable
        })
    }

    fn find(&self, account: &str) -> Result<Option<String>, CredentialStoreError> {
        let output = self.run(
            &[
                "find-generic-password",
                "-s",
                &self.service,
                "-a",
                account,
                "-w",
            ],
            None,
        )?;

        match output.code {
            Some(EXIT_SUCCESS) => encoding::decode(&output.stdout).map(Some),
            Some(EXIT_ITEM_NOT_FOUND) => Ok(None),
            _ => Err(CredentialStoreError::Unavailable),
        }
    }

    fn remove(&self, service: &str, account: &str) -> Result<(), CredentialStoreError> {
        let output = self.run(
            &["delete-generic-password", "-s", service, "-a", account],
            None,
        )?;

        match output.code {
            Some(EXIT_SUCCESS | EXIT_ITEM_NOT_FOUND) => Ok(()),
            _ => Err(CredentialStoreError::Unavailable),
        }
    }

    fn migrate(&self, account: &str, secret: &str) {
        if let Err(error) = self.set(account, secret) {
            tracing::warn!(%error, "could not move the saved password to the new keychain item");
            return;
        }

        if let Err(error) = self.remove(&self.legacy_service, account) {
            tracing::warn!(%error, "could not delete the old keychain item");
        }
    }
}

impl SecretBackend for SecurityToolBackend {
    fn set(&self, account: &str, secret: &str) -> Result<(), CredentialStoreError> {
        ensure_safe_account(account)?;
        let command = encoding::add_command(&self.service, account, secret)?;

        if self.run(&["-i"], Some(&command))?.code != Some(EXIT_SUCCESS) {
            return Err(CredentialStoreError::Unavailable);
        }

        match self.find(account) {
            Ok(Some(stored)) if stored == secret => Ok(()),
            Ok(_) | Err(CredentialStoreError::Keyring) => {
                if let Err(error) = self.remove(&self.service, account) {
                    tracing::warn!(%error, "could not remove the unverified keychain item");
                }
                Err(CredentialStoreError::Unverified)
            }
            Err(error) => Err(error),
        }
    }

    fn get(&self, account: &str) -> Result<Option<String>, CredentialStoreError> {
        ensure_safe_account(account)?;

        if let Some(secret) = self.find(account)? {
            return Ok(Some(secret));
        }

        let Some(secret) = self.legacy.get(account)? else {
            return Ok(None);
        };
        self.migrate(account, &secret);

        Ok(Some(secret))
    }

    fn delete(&self, account: &str) -> Result<(), CredentialStoreError> {
        ensure_safe_account(account)?;

        let current = self.remove(&self.service, account);
        let legacy = self.remove(&self.legacy_service, account);

        current.and(legacy)
    }
}

const fn service(scope: DataScope) -> &'static str {
    match scope {
        DataScope::Installed => INSTALLED_SERVICE,
        DataScope::Development => DEVELOPMENT_SERVICE,
    }
}

fn ensure_safe_account(account: &str) -> Result<(), CredentialStoreError> {
    let is_safe = !account.is_empty()
        && account.chars().all(|character| {
            character.is_ascii_alphanumeric() || SAFE_ACCOUNT_PUNCTUATION.contains(&character)
        });

    if is_safe {
        Ok(())
    } else {
        Err(CredentialStoreError::InvalidAccount)
    }
}

#[cfg(test)]
mod tests;
