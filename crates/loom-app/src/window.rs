use std::sync::Arc;

use anyhow::Result;
use loom_ui::{
    MediaSource, ServerConnector, SettingsStore, Startup, Updater, app, startup_failure_app,
};

use crate::self_update::self_update;
use crate::startup_error::StartupError;
use crate::storage::Storage;

#[cfg(target_os = "windows")]
const WINDOWS_ICON_RESOURCE: u16 = 1;

pub(crate) fn run(storage: Storage) -> Result<()> {
    let Storage {
        connector,
        database,
        saved_server,
        settings,
        output_device,
        artwork,
    } = storage;
    let connector: Arc<dyn ServerConnector> = Arc::new(connector);
    let settings_store: Arc<dyn SettingsStore> = database;
    let startup = Startup {
        saved_server,
        settings,
        output_device,
        updater: self_update().map(|updater| Arc::new(updater) as Arc<dyn Updater>),
        media: Some(MediaSource::Native(artwork)),
    };
    prepare_process();
    if let Err(error) = app(startup, connector, settings_store).try_run() {
        tracing::error!(%error, "could not open the main window");
        anyhow::bail!("{error}");
    }
    Ok(())
}

pub(crate) fn show_failure(error: StartupError) -> Result<()> {
    error.log();
    prepare_process();
    if let Err(window_error) = startup_failure_app(error.failure).try_run() {
        tracing::error!(error = %window_error, "could not open the startup error window");
    }
    Err(error.cause)
}

fn prepare_process() {
    #[cfg(target_os = "windows")]
    rune::set_app_icon_resource(WINDOWS_ICON_RESOURCE);
    rune::orderly_exit();
}
