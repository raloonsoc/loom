use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result};
use loom_cache::{CoverArtStore, DataScope, Database, PasswordStore, PlaylistCoverStore};
use loom_domain::{OutputDeviceId, Server, Settings};
use loom_ui::SubsonicConnector;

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

pub(crate) fn open(scope: DataScope) -> Result<Storage> {
    let config_directory =
        dirs::config_dir().context("the configuration directory is unavailable")?;
    open_under(scope, &config_directory, dirs::cache_dir().as_deref())
}

fn open_under(
    scope: DataScope,
    config_directory: &Path,
    cache_directory: Option<&Path>,
) -> Result<Storage> {
    let app_directory = config_directory.join(scope.folder_name());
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
    let passwords = PasswordStore::new(scope, app_directory.join(CREDENTIALS_DIRECTORY));
    let playlist_covers = Arc::new(PlaylistCoverStore::new(
        app_directory.join(PLAYLIST_COVERS_DIRECTORY),
    ));
    let covers_directory = cache_directory
        .map_or_else(
            || app_directory.clone(),
            |cache| cache.join(scope.folder_name()),
        )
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

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use loom_domain::{CoverArtId, ServerId};

    use super::*;
    use crate::test_support::temporary_directory;

    const CONFIG: &str = "config";
    const CACHE: &str = "cache";
    const INSTALLED_FOLDER: &str = "loom";
    const DEVELOPMENT_FOLDER: &str = "loom-dev";
    const INSTALLED_DATABASE: &[u8] = b"the database of the installed app";

    #[test]
    fn the_installed_app_keeps_its_data_in_the_loom_folder() -> Result<()> {
        let root = temporary_directory()?;

        let storage = open_in(&root, DataScope::Installed)?;

        assert!(database_file(&root, INSTALLED_FOLDER).is_file());
        assert!(cover_path(&storage)?.starts_with(root.join(CACHE).join(INSTALLED_FOLDER)));
        drop(storage);
        fs::remove_dir_all(&root)?;
        Ok(())
    }

    #[test]
    fn a_development_build_leaves_the_installed_database_unchanged() -> Result<()> {
        let root = temporary_directory()?;
        let installed = database_file(&root, INSTALLED_FOLDER);
        fs::create_dir_all(root.join(CONFIG).join(INSTALLED_FOLDER))?;
        fs::write(&installed, INSTALLED_DATABASE)?;

        let storage = open_in(&root, DataScope::Development)?;

        assert_eq!(fs::read(&installed)?, INSTALLED_DATABASE);
        assert!(database_file(&root, DEVELOPMENT_FOLDER).is_file());
        assert!(cover_path(&storage)?.starts_with(root.join(CACHE).join(DEVELOPMENT_FOLDER)));
        drop(storage);
        fs::remove_dir_all(&root)?;
        Ok(())
    }

    fn open_in(root: &Path, scope: DataScope) -> Result<Storage> {
        open_under(scope, &root.join(CONFIG), Some(&root.join(CACHE)))
    }

    fn database_file(root: &Path, folder: &str) -> PathBuf {
        root.join(CONFIG).join(folder).join(DATABASE_FILE)
    }

    fn cover_path(storage: &Storage) -> Result<PathBuf> {
        Ok(storage.artwork.path_for(
            &ServerId::try_from("server-1")?,
            &CoverArtId::try_from("cover-1")?,
        ))
    }
}
