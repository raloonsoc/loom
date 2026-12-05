use std::fs;

use anyhow::{Context, Result};
use loom_cache::{Database, PasswordStore};
use loom_domain::Server;
use loom_ui::SubsonicConnector;

use crate::logging::APP_DIRECTORY;

const DATABASE_FILE: &str = "loom.sqlite3";
const CREDENTIALS_DIRECTORY: &str = "credentials";

pub(crate) struct Storage {
    pub(crate) connector: SubsonicConnector,
    pub(crate) saved_server: Option<Server>,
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
    let passwords = PasswordStore::new(app_directory.join(CREDENTIALS_DIRECTORY));

    Ok(Storage {
        connector: SubsonicConnector::new(database, passwords),
        saved_server,
    })
}
