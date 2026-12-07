use std::fs;
use std::io;
use std::path::PathBuf;

use loom_domain::{PlaylistId, ServerId};

use crate::cover_art_store::{partial_path, write_and_rename};
use crate::error::CacheError;

const KEY_SEPARATOR: &[u8] = &[0];

pub struct PlaylistCoverStore {
    root: PathBuf,
}

impl PlaylistCoverStore {
    #[must_use]
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    fn path_for(&self, server: &ServerId, playlist: &PlaylistId) -> PathBuf {
        let key = blake3::Hasher::new()
            .update(server.as_ref().as_bytes())
            .update(KEY_SEPARATOR)
            .update(playlist.as_ref().as_bytes())
            .finalize();
        self.root.join(key.to_hex().as_str())
    }

    /// # Errors
    ///
    /// Returns [`CacheError::CoverArt`] when the folder cannot be created or
    /// the image cannot be written.
    #[tracing::instrument(skip_all, fields(server = %server, playlist_id = %playlist))]
    pub fn save(
        &self,
        server: &ServerId,
        playlist: &PlaylistId,
        image: &[u8],
    ) -> Result<(), CacheError> {
        fs::create_dir_all(&self.root)?;
        let path = self.path_for(server, playlist);
        let partial = partial_path(&path);
        if let Err(error) = write_and_rename(image, &partial, &path) {
            if let Err(cleanup) = fs::remove_file(&partial)
                && cleanup.kind() != io::ErrorKind::NotFound
            {
                tracing::warn!(error = %cleanup, "could not remove a partial playlist cover");
            }
            return Err(error.into());
        }
        Ok(())
    }

    /// # Errors
    ///
    /// Returns [`CacheError::CoverArt`] when a saved image cannot be read.
    pub fn load(
        &self,
        server: &ServerId,
        playlist: &PlaylistId,
    ) -> Result<Option<Vec<u8>>, CacheError> {
        match fs::read(self.path_for(server, playlist)) {
            Ok(image) => Ok(Some(image)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    /// # Errors
    ///
    /// Returns [`CacheError::CoverArt`] when the saved image cannot be removed.
    pub fn remove(&self, server: &ServerId, playlist: &PlaylistId) -> Result<(), CacheError> {
        match fs::remove_file(self.path_for(server, playlist)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error.into()),
            Ok(()) | Err(_) => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use super::*;
    use crate::test_support::TemporaryDirectory;

    const PLAYLIST: &str = "pl-night-drive";
    const FIRST_SERVER: &str = "server-1";
    const SECOND_SERVER: &str = "server-2";
    const IMAGE: &[u8] = b"chosen image";
    const NEWER_IMAGE: &[u8] = b"newer image";

    type TestResult = Result<(), Box<dyn Error>>;

    fn ids(server: &str) -> Result<(ServerId, PlaylistId), Box<dyn Error>> {
        Ok((ServerId::try_from(server)?, PlaylistId::try_from(PLAYLIST)?))
    }

    #[test]
    fn loads_the_saved_image() -> TestResult {
        let directory = TemporaryDirectory::new();
        let store = PlaylistCoverStore::new(directory.path.join("covers"));
        let (server, playlist) = ids(FIRST_SERVER)?;

        store.save(&server, &playlist, IMAGE)?;

        assert_eq!(store.load(&server, &playlist)?.as_deref(), Some(IMAGE));
        Ok(())
    }

    #[test]
    fn has_no_image_until_one_is_saved() -> TestResult {
        let directory = TemporaryDirectory::new();
        let store = PlaylistCoverStore::new(directory.path.clone());
        let (server, playlist) = ids(FIRST_SERVER)?;

        assert_eq!(store.load(&server, &playlist)?, None);
        Ok(())
    }

    #[test]
    fn saving_again_replaces_the_image() -> TestResult {
        let directory = TemporaryDirectory::new();
        let store = PlaylistCoverStore::new(directory.path.clone());
        let (server, playlist) = ids(FIRST_SERVER)?;

        store.save(&server, &playlist, IMAGE)?;
        store.save(&server, &playlist, NEWER_IMAGE)?;

        assert_eq!(
            store.load(&server, &playlist)?.as_deref(),
            Some(NEWER_IMAGE)
        );
        Ok(())
    }

    #[test]
    fn removing_forgets_the_image_and_tolerates_a_missing_one() -> TestResult {
        let directory = TemporaryDirectory::new();
        let store = PlaylistCoverStore::new(directory.path.clone());
        let (server, playlist) = ids(FIRST_SERVER)?;

        store.save(&server, &playlist, IMAGE)?;
        store.remove(&server, &playlist)?;
        store.remove(&server, &playlist)?;

        assert_eq!(store.load(&server, &playlist)?, None);
        Ok(())
    }

    #[test]
    fn keeps_each_server_separate() -> TestResult {
        let directory = TemporaryDirectory::new();
        let store = PlaylistCoverStore::new(directory.path.clone());
        let (first, playlist) = ids(FIRST_SERVER)?;
        let (second, _) = ids(SECOND_SERVER)?;

        store.save(&first, &playlist, IMAGE)?;

        assert_eq!(store.load(&second, &playlist)?, None);
        Ok(())
    }
}
