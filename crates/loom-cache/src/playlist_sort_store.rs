use std::path::PathBuf;

use loom_domain::{PlaylistId, PlaylistSort, ServerId};

use crate::error::{CacheError, InvalidRow};
use crate::playlist_files::PlaylistFiles;

pub struct PlaylistSortStore {
    files: PlaylistFiles,
}

impl PlaylistSortStore {
    #[must_use]
    pub fn new(root: PathBuf) -> Self {
        Self {
            files: PlaylistFiles::new(root),
        }
    }

    /// # Errors
    ///
    /// Returns [`CacheError::PlaylistSort`] when the choice cannot be written.
    #[tracing::instrument(skip_all, fields(server = %server, playlist_id = %playlist))]
    pub fn save(
        &self,
        server: &ServerId,
        playlist: &PlaylistId,
        sort: PlaylistSort,
    ) -> Result<(), CacheError> {
        if sort == PlaylistSort::default() {
            self.files.remove(server, playlist)
        } else {
            self.files
                .save(server, playlist, sort.to_string().as_bytes())
        }
        .map_err(CacheError::PlaylistSort)
    }

    /// # Errors
    ///
    /// Returns [`CacheError`] when the saved choice cannot be read or is not
    /// one that Loom knows.
    pub fn load(
        &self,
        server: &ServerId,
        playlist: &PlaylistId,
    ) -> Result<PlaylistSort, CacheError> {
        let Some(saved) = self
            .files
            .load(server, playlist)
            .map_err(CacheError::PlaylistSort)?
        else {
            return Ok(PlaylistSort::default());
        };
        Ok(String::from_utf8_lossy(&saved)
            .parse()
            .map_err(InvalidRow::from)?)
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::fs;

    use super::*;
    use crate::test_support::TemporaryDirectory;

    const SERVER: &str = "server-1";
    const OTHER_SERVER: &str = "server-2";
    const PLAYLIST: &str = "pl-night-drive";
    const OTHER_PLAYLIST: &str = "pl-morning";

    type TestResult = Result<(), Box<dyn Error>>;

    #[test]
    fn a_playlist_keeps_its_own_order_after_loom_is_opened_again() -> TestResult {
        let directory = TemporaryDirectory::new();
        let (server, playlist) = (ServerId::try_from(SERVER)?, PlaylistId::try_from(PLAYLIST)?);
        PlaylistSortStore::new(directory.path.clone()).save(
            &server,
            &playlist,
            PlaylistSort::NewestFirst,
        )?;

        let reopened = PlaylistSortStore::new(directory.path.clone());
        assert_eq!(
            reopened.load(&server, &playlist)?,
            PlaylistSort::NewestFirst
        );
        assert_eq!(
            reopened.load(&server, &PlaylistId::try_from(OTHER_PLAYLIST)?)?,
            PlaylistSort::PlaylistOrder
        );
        assert_eq!(
            reopened.load(&ServerId::try_from(OTHER_SERVER)?, &playlist)?,
            PlaylistSort::PlaylistOrder
        );
        Ok(())
    }

    #[test]
    fn going_back_to_the_playlist_order_leaves_no_file() -> TestResult {
        let directory = TemporaryDirectory::new();
        let store = PlaylistSortStore::new(directory.path.clone());
        let (server, playlist) = (ServerId::try_from(SERVER)?, PlaylistId::try_from(PLAYLIST)?);

        store.save(&server, &playlist, PlaylistSort::NewestFirst)?;
        store.save(&server, &playlist, PlaylistSort::PlaylistOrder)?;

        assert_eq!(store.load(&server, &playlist)?, PlaylistSort::PlaylistOrder);
        assert_eq!(fs::read_dir(&directory.path)?.count(), 0);
        Ok(())
    }

    #[test]
    fn a_choice_from_a_newer_loom_is_an_error_and_not_another_order() -> TestResult {
        let directory = TemporaryDirectory::new();
        let (server, playlist) = (ServerId::try_from(SERVER)?, PlaylistId::try_from(PLAYLIST)?);
        PlaylistFiles::new(directory.path.clone()).save(&server, &playlist, b"by-mood")?;

        let loaded = PlaylistSortStore::new(directory.path.clone()).load(&server, &playlist);

        assert!(matches!(
            loaded,
            Err(CacheError::InvalidRow(InvalidRow::Setting(_)))
        ));
        Ok(())
    }
}
