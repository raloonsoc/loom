use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

use loom_domain::{CoverArtId, ServerId};

use crate::error::CacheError;

const DEFAULT_CAPACITY_BYTES: u64 = 64 * 1024 * 1024;
const KEY_SEPARATOR: &[u8] = &[0];
const PARTIAL_EXTENSION: &str = "partial";

pub struct CoverArtStore {
    root: PathBuf,
    capacity: u64,
}

struct CachedCover {
    path: PathBuf,
    size: u64,
    modified: SystemTime,
}

impl CoverArtStore {
    #[must_use]
    pub fn new(root: PathBuf) -> Self {
        Self::with_capacity(root, DEFAULT_CAPACITY_BYTES)
    }

    #[must_use]
    pub fn with_capacity(root: PathBuf, capacity: u64) -> Self {
        Self { root, capacity }
    }

    #[must_use]
    pub fn path_for(&self, server: &ServerId, cover: &CoverArtId) -> PathBuf {
        let key = blake3::Hasher::new()
            .update(server.as_ref().as_bytes())
            .update(KEY_SEPARATOR)
            .update(cover.as_ref().as_bytes())
            .finalize();
        self.root.join(key.to_hex().as_str())
    }

    /// # Errors
    ///
    /// Returns [`CacheError::CoverArt`] when the cache folder cannot be
    /// created or the artwork cannot be read or written.
    #[tracing::instrument(skip_all, fields(server = %server, cover_art_id = %cover))]
    pub fn store(
        &self,
        server: &ServerId,
        cover: &CoverArtId,
        artwork: impl Read,
    ) -> Result<PathBuf, CacheError> {
        fs::create_dir_all(&self.root)?;
        let path = self.path_for(server, cover);
        let partial = partial_path(&path);
        if let Err(error) = write_and_rename(artwork, &partial, &path) {
            if let Err(cleanup) = fs::remove_file(&partial)
                && cleanup.kind() != io::ErrorKind::NotFound
            {
                tracing::warn!(error = %cleanup, "could not remove a partial cover art file");
            }
            return Err(error.into());
        }
        self.evict_beyond_capacity(&path);
        Ok(path)
    }

    fn evict_beyond_capacity(&self, keep: &Path) {
        let mut covers = match self.cached_covers() {
            Ok(covers) => covers,
            Err(error) => {
                tracing::warn!(%error, "could not list the cover art cache");
                return;
            }
        };
        let mut total: u64 = covers.iter().map(|cover| cover.size).sum();
        covers.sort_by_key(|cover| cover.modified);
        for cover in covers {
            if total <= self.capacity {
                return;
            }
            if cover.path == keep {
                continue;
            }
            match fs::remove_file(&cover.path) {
                Ok(()) => total = total.saturating_sub(cover.size),
                Err(error) => tracing::warn!(%error, "could not evict a cached cover"),
            }
        }
    }

    fn cached_covers(&self) -> io::Result<Vec<CachedCover>> {
        let mut covers = Vec::new();
        for entry in fs::read_dir(&self.root)? {
            let entry = entry?;
            let path = entry.path();
            if path
                .extension()
                .is_some_and(|extension| extension == PARTIAL_EXTENSION)
            {
                continue;
            }
            let metadata = entry.metadata()?;
            if !metadata.is_file() {
                continue;
            }
            covers.push(CachedCover {
                path,
                size: metadata.len(),
                modified: metadata.modified()?,
            });
        }
        Ok(covers)
    }
}

pub(crate) fn partial_path(path: &Path) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
    path.with_extension(format!(
        "{}-{unique}.{PARTIAL_EXTENSION}",
        std::process::id()
    ))
}

pub(crate) fn write_and_rename(
    mut artwork: impl Read,
    partial: &Path,
    path: &Path,
) -> io::Result<()> {
    let mut file = File::create(partial)?;
    io::copy(&mut artwork, &mut file)?;
    file.sync_all()?;
    drop(file);
    fs::rename(partial, path)
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::io::Cursor;
    use std::thread;
    use std::time::Duration;

    use super::*;
    use crate::test_support::TemporaryDirectory;

    const COVER: &str = "al-1";
    const FIRST_SERVER: &str = "server-1";
    const SECOND_SERVER: &str = "server-2";
    const ARTWORK: &[u8] = b"complete artwork";
    const NEWER_ARTWORK: &[u8] = b"newer artwork";
    const SMALL_CAPACITY: u64 = 40;
    const COVER_SIZE: usize = 16;
    const EVICTION_COVERS: [&str; 3] = ["al-1", "al-2", "al-3"];
    const MODIFICATION_GAP: Duration = Duration::from_millis(20);

    type TestResult = Result<(), Box<dyn Error>>;

    struct FailingHalfway {
        sent: bool,
    }

    impl Read for FailingHalfway {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            if self.sent {
                return Err(io::Error::other("connection dropped"));
            }
            self.sent = true;
            let half = &ARTWORK[..ARTWORK.len() / 2];
            buffer[..half.len()].copy_from_slice(half);
            Ok(half.len())
        }
    }

    fn failing_halfway() -> FailingHalfway {
        FailingHalfway { sent: false }
    }

    fn ids(server: &str, cover: &str) -> Result<(ServerId, CoverArtId), Box<dyn Error>> {
        Ok((ServerId::try_from(server)?, CoverArtId::try_from(cover)?))
    }

    fn files_in(directory: &Path) -> io::Result<Vec<PathBuf>> {
        fs::read_dir(directory)?
            .map(|entry| entry.map(|entry| entry.path()))
            .collect()
    }

    #[test]
    fn the_same_cover_on_two_servers_is_stored_at_different_paths() -> TestResult {
        let directory = TemporaryDirectory::new();
        let store = CoverArtStore::new(directory.path.clone());
        let (first, cover) = ids(FIRST_SERVER, COVER)?;
        let (second, _) = ids(SECOND_SERVER, COVER)?;

        let first_path = store.store(&first, &cover, ARTWORK)?;
        let second_path = store.store(&second, &cover, NEWER_ARTWORK)?;

        assert_ne!(first_path, second_path);
        assert_eq!(fs::read(first_path)?, ARTWORK);
        assert_eq!(fs::read(second_path)?, NEWER_ARTWORK);
        Ok(())
    }

    #[test]
    fn stores_the_artwork_where_path_for_points() -> TestResult {
        let directory = TemporaryDirectory::new();
        let store = CoverArtStore::new(directory.path.clone());
        let (server, cover) = ids(FIRST_SERVER, COVER)?;

        let stored = store.store(&server, &cover, ARTWORK)?;

        assert_eq!(stored, store.path_for(&server, &cover));
        assert_eq!(fs::read(stored)?, ARTWORK);
        Ok(())
    }

    #[test]
    fn a_failed_write_never_leaves_a_partial_file_at_the_final_path() -> TestResult {
        let directory = TemporaryDirectory::new();
        let store = CoverArtStore::new(directory.path.clone());
        let (server, cover) = ids(FIRST_SERVER, COVER)?;

        let stored = store.store(&server, &cover, failing_halfway());

        assert!(stored.is_err());
        assert!(!store.path_for(&server, &cover).exists());
        assert_eq!(files_in(&directory.path)?, Vec::<PathBuf>::new());
        Ok(())
    }

    #[test]
    fn a_failed_overwrite_keeps_the_previous_complete_artwork() -> TestResult {
        let directory = TemporaryDirectory::new();
        let store = CoverArtStore::new(directory.path.clone());
        let (server, cover) = ids(FIRST_SERVER, COVER)?;
        store.store(&server, &cover, ARTWORK)?;

        let stored = store.store(&server, &cover, failing_halfway());

        assert!(stored.is_err());
        assert_eq!(fs::read(store.path_for(&server, &cover))?, ARTWORK);
        Ok(())
    }

    #[test]
    fn evicts_the_oldest_covers_once_the_store_is_over_capacity() -> TestResult {
        let directory = TemporaryDirectory::new();
        let store = CoverArtStore::with_capacity(directory.path.clone(), SMALL_CAPACITY);
        let server = ServerId::try_from(FIRST_SERVER)?;
        let covers = EVICTION_COVERS
            .into_iter()
            .map(CoverArtId::try_from)
            .collect::<Result<Vec<_>, _>>()?;

        for cover in &covers {
            store.store(&server, cover, Cursor::new(vec![0; COVER_SIZE]))?;
            thread::sleep(MODIFICATION_GAP);
        }

        let kept: Vec<bool> = covers
            .iter()
            .map(|cover| store.path_for(&server, cover).exists())
            .collect();
        assert_eq!(kept, [false, true, true]);
        Ok(())
    }
}
