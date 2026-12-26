use std::sync::Arc;

use anyhow::{Context, Result};
use loom_cache::{PasswordStore, PlaylistCoverStore};
use loom_domain::WindowMaterial;
use loom_ui_rune::{
    MediaSource, ServerConnector, SettingsStore, Startup, SubsonicConnector, Updater, app,
};

#[path = "../src/logging.rs"]
mod logging;
#[path = "../src/self_update.rs"]
mod self_update;
#[path = "../src/storage.rs"]
mod storage;

const CREDENTIALS_DIRECTORY: &str = "credentials";
const PLAYLIST_COVERS_DIRECTORY: &str = "playlist-covers";
const MATERIAL_SHORTCUT: char = 'k';

fn main() -> Result<()> {
    let logs_directory = logging::logs_directory()?;
    let _worker_guard = logging::init(&logs_directory)?;
    let storage = storage::open()?;
    let storage::Storage {
        connector,
        database,
        saved_server,
        settings,
        output_device,
        artwork,
    } = storage;
    drop(connector);
    let app_directory = dirs::config_dir()
        .context("the configuration directory is unavailable")?
        .join(logging::APP_DIRECTORY);
    let passwords = PasswordStore::new(app_directory.join(CREDENTIALS_DIRECTORY));
    let playlist_covers = Arc::new(PlaylistCoverStore::new(
        app_directory.join(PLAYLIST_COVERS_DIRECTORY),
    ));
    let connector: Arc<dyn ServerConnector> = Arc::new(SubsonicConnector::new(
        Arc::clone(&database),
        passwords,
        playlist_covers,
    ));
    let settings_store: Arc<dyn SettingsStore> = database;
    let startup = Startup {
        saved_server,
        settings,
        output_device,
        updater: self_update::self_update().map(|updater| Arc::new(updater) as Arc<dyn Updater>),
        media: Some(MediaSource::Native(artwork)),
    };
    app(startup, connector, settings_store)
        .on_key_capture(|shell, event, tx| {
            if !event.is_command(MATERIAL_SHORTCUT) {
                return false;
            }
            let next = match shell.settings.window_material {
                WindowMaterial::Opaque => WindowMaterial::Blurred,
                WindowMaterial::Blurred => WindowMaterial::Glass,
                WindowMaterial::Glass => WindowMaterial::Opaque,
            };
            shell.set_material(next, tx);
            true
        })
        .run();
    Ok(())
}
