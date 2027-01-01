use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result};
use loom_cache::{
    CoverArtStore, DataScope, Database, LibraryStore, PasswordStore, PlaylistCoverStore,
    PlaylistSortStore,
};
use loom_domain::{OutputDeviceId, Server, Settings};
use loom_ui::SubsonicConnector;

use crate::startup_error::StartupError;

const DATABASE_FILE: &str = "loom.sqlite3";
const CREDENTIALS_DIRECTORY: &str = "credentials";
const COVERS_DIRECTORY: &str = "covers";
const PLAYLIST_COVERS_DIRECTORY: &str = "playlist-covers";
const LIBRARY_FILE: &str = "library.sqlite3";
const PLAYLIST_SORTS_DIRECTORY: &str = "playlist-sorts";

pub(crate) struct Storage {
    pub(crate) connector: SubsonicConnector,
    pub(crate) database: Arc<Mutex<Database>>,
    pub(crate) saved_server: Option<Server>,
    pub(crate) settings: Settings,
    pub(crate) output_device: Option<OutputDeviceId>,
    pub(crate) artwork: Arc<CoverArtStore>,
}

pub(crate) fn open(scope: DataScope) -> Result<Storage, StartupError> {
    let config_directory = dirs::config_dir()
        .context("the configuration directory is unavailable")
        .map_err(StartupError::config_folder)?;
    open_under(scope, &config_directory, dirs::cache_dir().as_deref())
        .map_err(StartupError::opening_data)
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
    let playlist_sorts = Arc::new(PlaylistSortStore::new(
        app_directory.join(PLAYLIST_SORTS_DIRECTORY),
    ));
    let cache_directory = cache_directory.map_or_else(
        || app_directory.clone(),
        |cache| cache.join(scope.folder_name()),
    );
    let library = open_library(cache_directory.join(LIBRARY_FILE))?;
    let artwork = Arc::new(CoverArtStore::new(cache_directory.join(COVERS_DIRECTORY)));

    Ok(Storage {
        connector: SubsonicConnector::new(
            Arc::clone(&database),
            passwords,
            (playlist_covers, playlist_sorts),
            (Arc::new(Mutex::new(library)), Arc::clone(&artwork)),
        ),
        database,
        saved_server,
        settings,
        output_device,
        artwork,
    })
}

fn open_library(path: PathBuf) -> Result<LibraryStore> {
    LibraryStore::open(path)
        .or_else(|error| {
            tracing::warn!(%error, "the library will not be kept on this computer");
            LibraryStore::open_in_memory()
        })
        .context("failed to prepare the library copy")
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;

    use loom_cache::CoverKey;
    use loom_domain::{CoverArtId, ServerId};

    use loom_ui::StartupFailure;

    use super::*;
    use crate::test_support::temporary_directory;

    const CONFIG: &str = "config";
    const CACHE: &str = "cache";
    const INSTALLED_FOLDER: &str = "loom";
    const DEVELOPMENT_FOLDER: &str = "loom-dev";
    const SCHEMA_VERSION_OFFSET: usize = 60;
    const NEWER_VERSION: [u8; 4] = 99_u32.to_be_bytes();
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

    #[test]
    fn a_database_from_a_newer_loom_asks_for_an_update_and_stays_unchanged() -> Result<()> {
        let root = temporary_directory()?;
        let database = database_file(&root, INSTALLED_FOLDER);
        drop(open_in(&root, DataScope::Installed)?);
        let mut contents = fs::read(&database)?;
        contents[SCHEMA_VERSION_OFFSET..][..NEWER_VERSION.len()].copy_from_slice(&NEWER_VERSION);
        fs::write(&database, &contents)?;

        let failure = failure_in(&root);

        assert_eq!(failure, Some(StartupFailure::NewerData));
        assert_eq!(fs::read(&database)?, contents);
        fs::remove_dir_all(&root)?;
        Ok(())
    }

    #[test]
    fn a_damaged_database_has_its_own_message_and_stays_unchanged() -> Result<()> {
        let root = temporary_directory()?;
        let database = database_file(&root, INSTALLED_FOLDER);
        fs::create_dir_all(root.join(CONFIG).join(INSTALLED_FOLDER))?;
        fs::write(&database, INSTALLED_DATABASE)?;

        let failure = failure_in(&root);

        assert_eq!(failure, Some(StartupFailure::DataUnavailable));
        assert_eq!(fs::read(&database)?, INSTALLED_DATABASE);
        fs::remove_dir_all(&root)?;
        Ok(())
    }

    #[test]
    fn the_library_copy_is_in_the_cache_and_a_damaged_one_does_not_stop_loom() -> Result<()> {
        let root = temporary_directory()?;
        let copy = root.join(CACHE).join(INSTALLED_FOLDER).join(LIBRARY_FILE);
        drop(open_in(&root, DataScope::Installed)?);
        assert!(copy.is_file());
        fs::write(&copy, INSTALLED_DATABASE)?;

        drop(open_in(&root, DataScope::Installed)?);

        assert_ne!(fs::read(&copy)?, INSTALLED_DATABASE);
        fs::remove_dir_all(&root)?;
        Ok(())
    }

    fn failure_in(root: &Path) -> Option<StartupFailure> {
        open_in(root, DataScope::Installed)
            .map_err(StartupError::opening_data)
            .err()
            .map(|error| error.failure)
    }

    fn open_in(root: &Path, scope: DataScope) -> Result<Storage> {
        open_under(scope, &root.join(CONFIG), Some(&root.join(CACHE)))
    }

    fn database_file(root: &Path, folder: &str) -> PathBuf {
        root.join(CONFIG).join(folder).join(DATABASE_FILE)
    }

    fn cover_path(storage: &Storage) -> Result<PathBuf> {
        Ok(storage.artwork.path_for(&CoverKey {
            server: ServerId::try_from("server-1")?,
            cover: CoverArtId::try_from("cover-1")?,
            side: NonZeroU32::MIN,
        }))
    }
}
