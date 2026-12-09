use loom_update::{AvailableUpdate, PreparedUpdate, SelfUpdate, UpdateError};

pub trait Updater: Send + Sync {
    /// # Errors
    ///
    /// Returns [`UpdateError`] when the latest release cannot be fetched or read.
    fn check(&self) -> Result<Option<AvailableUpdate>, UpdateError>;

    /// # Errors
    ///
    /// Returns [`UpdateError`] when the update cannot be downloaded, verified or installed.
    fn prepare(&self, update: &AvailableUpdate) -> Result<PreparedUpdate, UpdateError>;

    /// # Errors
    ///
    /// Returns [`UpdateError`] when the updated Loom cannot be started.
    fn apply(&self, prepared: &PreparedUpdate) -> Result<(), UpdateError>;
}

impl Updater for SelfUpdate {
    fn check(&self) -> Result<Option<AvailableUpdate>, UpdateError> {
        SelfUpdate::check(self)
    }

    fn prepare(&self, update: &AvailableUpdate) -> Result<PreparedUpdate, UpdateError> {
        SelfUpdate::prepare(self, update)
    }

    fn apply(&self, prepared: &PreparedUpdate) -> Result<(), UpdateError> {
        SelfUpdate::apply(self, prepared)
    }
}
