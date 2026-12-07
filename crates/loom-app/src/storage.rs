use std::fs;
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result};
use loom_cache::{CoverArtStore, Database, PasswordStore, PlaylistCoverStore};
use loom_domain::{OutputDeviceId, Server, Settings};
use loom_ui::SubsonicConnector;

use crate::logging::APP_DIRECTORY;

const DATABASE_FILE: &str = "loom.sqlite3";
const CREDENTIALS_DIRECTORY: &str = "credentials";
const COVERS_DIRECTORY: &str = "covers";
const PLAYLIST_COVERS_DIRECTORY: &str = "playlist-covers";

pub(crate) struct Storage {
    pub(crate) connector: SubsonicConnector,
    pub(crate) database: Arc<Mutex<Database>>,
    pub(crate) saved_server: Option<Server>,
    pub(crate) settings: Settings,
    pub(crate) output_device: Option<OutputDeviceId>,
    pub(crate) artwork: Arc<CoverArtStore>,
}

pub(crate) fn open() -> Result<Storage> {
    let app_directory = dirs::config_dir()
        .context("the configuration directory is unavailable")?
        .join(APP_DIRECTORY);
    fs::create_dir_all(&app_directory).context("failed to create the app directory")?;

    let database = Database::open(&app_directory.join(DATABASE_FILE))
        .context("failed to open the library database")?;
    let saved_server = database
        .servers()
        .context("failed to read the saved servers")?
        .into_iter()
        .next();
    let settings = database
        .settings()
        .context("failed to read the saved settings")?;
    let output_device = database
        .output_device()
        .context("failed to read the chosen audio output")?;
    let database = Arc::new(Mutex::new(database));
    let passwords = PasswordStore::new(app_directory.join(CREDENTIALS_DIRECTORY));
    let playlist_covers = Arc::new(PlaylistCoverStore::new(
        app_directory.join(PLAYLIST_COVERS_DIRECTORY),
    ));
    let covers_directory = dirs::cache_dir()
        .map_or_else(|| app_directory.clone(), |cache| cache.join(APP_DIRECTORY))
        .join(COVERS_DIRECTORY);

    Ok(Storage {
        connector: SubsonicConnector::new(Arc::clone(&database), passwords, playlist_covers),
        database,
        saved_server,
        settings,
        output_device,
        artwork: Arc::new(CoverArtStore::new(covers_directory)),
    })
}
