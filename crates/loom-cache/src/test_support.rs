use std::collections::HashMap;
use std::fmt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Level, Metadata, Subscriber};

use crate::password_store::{CredentialStoreError, SecretBackend};

const TEMPORARY_DATABASE_PREFIX: &str = "loom-cache";
const TEMPORARY_DIRECTORY_PREFIX: &str = "loom-cache-directory";
const DATABASE_EXTENSION: &str = "sqlite";

pub(crate) struct TemporaryDatabase {
    pub(crate) path: PathBuf,
}

impl TemporaryDatabase {
    #[must_use]
    pub(crate) fn new() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);

        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);

        Self {
            path: std::env::temp_dir().join(format!(
                "{TEMPORARY_DATABASE_PREFIX}-{}-{unique}.{DATABASE_EXTENSION}",
                std::process::id()
            )),
        }
    }
}

impl Default for TemporaryDatabase {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for TemporaryDatabase {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

pub(crate) struct TemporaryDirectory {
    pub(crate) path: PathBuf,
}

impl TemporaryDirectory {
    #[must_use]
    pub(crate) fn new() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);

        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "{TEMPORARY_DIRECTORY_PREFIX}-{}-{unique}",
            std::process::id()
        ));
        let _ = std::fs::create_dir_all(&path);

        Self { path }
    }
}

impl Default for TemporaryDirectory {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for TemporaryDirectory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

pub(crate) fn recorded_warnings(collector: &Arc<Mutex<Vec<String>>>) -> Vec<String> {
    collector
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

pub(crate) struct WarningSubscriber {
    warnings: Arc<Mutex<Vec<String>>>,
    next_span: AtomicU64,
}

impl WarningSubscriber {
    pub(crate) fn new(warnings: Arc<Mutex<Vec<String>>>) -> Self {
        Self {
            warnings,
            next_span: AtomicU64::new(1),
        }
    }
}

#[derive(Default)]
pub(crate) struct MessageVisitor {
    message: Option<String>,
}

impl Visit for MessageVisitor {
    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        if field.name() == "message" {
            self.message = Some(format!("{value:?}"));
        }
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == "message" {
            self.message = Some(value.to_owned());
        }
    }
}

impl Subscriber for WarningSubscriber {
    fn enabled(&self, _metadata: &Metadata<'_>) -> bool {
        true
    }

    fn new_span(&self, _span: &Attributes<'_>) -> Id {
        Id::from_u64(self.next_span.fetch_add(1, Ordering::Relaxed))
    }

    fn record(&self, _span: &Id, _values: &Record<'_>) {}

    fn record_follows_from(&self, _span: &Id, _follows: &Id) {}

    fn event(&self, event: &Event<'_>) {
        if event.metadata().level() != &Level::WARN {
            return;
        }

        let mut visitor = MessageVisitor::default();
        event.record(&mut visitor);
        self.warnings
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(visitor.message.unwrap_or_default());
    }

    fn enter(&self, _span: &Id) {}

    fn exit(&self, _span: &Id) {}
}

#[derive(Clone, Default)]
pub(crate) struct MemoryBackend {
    entries: Arc<Mutex<HashMap<String, String>>>,
}

impl MemoryBackend {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn contains(&self, account: &str) -> bool {
        self.entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains_key(account)
    }
}

impl SecretBackend for MemoryBackend {
    fn set(&self, account: &str, secret: &str) -> Result<(), CredentialStoreError> {
        self.entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(account.to_owned(), secret.to_owned());

        Ok(())
    }

    fn get(&self, account: &str) -> Result<Option<String>, CredentialStoreError> {
        Ok(self
            .entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(account)
            .cloned())
    }

    fn delete(&self, account: &str) -> Result<(), CredentialStoreError> {
        self.entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(account);

        Ok(())
    }
}

pub(crate) struct UnavailableBackend;

impl SecretBackend for UnavailableBackend {
    fn set(&self, _account: &str, _secret: &str) -> Result<(), CredentialStoreError> {
        Err(CredentialStoreError::Unavailable)
    }

    fn get(&self, _account: &str) -> Result<Option<String>, CredentialStoreError> {
        Err(CredentialStoreError::Unavailable)
    }

    fn delete(&self, _account: &str) -> Result<(), CredentialStoreError> {
        Err(CredentialStoreError::Unavailable)
    }
}
