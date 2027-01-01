mod index;

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Read};
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, SystemTime};

use loom_domain::{CoverArtId, ServerId};

use self::index::{Entry, Index};
use crate::error::CacheError;

const DEFAULT_CAPACITY_BYTES: u64 = 500 * 1024 * 1024;
const CHECK_INTERVAL: Duration = Duration::from_hours(24);
const KEY_SEPARATOR: &[u8] = &[0];
const PARTIAL_EXTENSION: &str = "partial";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverKey {
    pub server: ServerId,
    pub cover: CoverArtId,
    pub side: NonZeroU32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Freshness {
    Checked,
    Due,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredCover {
    pub bytes: Vec<u8>,
    pub freshness: Freshness,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Durability {
    Synced,
    LeftToTheSystem,
}

pub struct CoverArtStore {
    root: PathBuf,
    capacity: u64,
    index: Mutex<Index>,
    listed: OnceLock<()>,
}

impl CoverArtStore {
    #[must_use]
    pub fn new(root: PathBuf) -> Self {
        Self::with_capacity(root, DEFAULT_CAPACITY_BYTES)
    }

    #[must_use]
    pub fn with_capacity(root: PathBuf, capacity: u64) -> Self {
        Self {
            root,
            capacity,
            index: Mutex::default(),
            listed: OnceLock::new(),
        }
    }

    pub fn list(&self) {
        self.listed.get_or_init(|| {
            let found = list_covers(&self.root).unwrap_or_else(|error| {
                if error.kind() != io::ErrorKind::NotFound {
                    tracing::warn!(%error, "could not list the covers on this computer");
                }
                HashMap::new()
            });
            self.index().add_found(found);
        });
    }

    #[must_use]
    pub fn path_for(&self, key: &CoverKey) -> PathBuf {
        let name = blake3::Hasher::new()
            .update(key.cover.as_ref().as_bytes())
            .update(KEY_SEPARATOR)
            .update(&key.side.get().to_le_bytes())
            .finalize();
        self.folder_of(&key.server).join(name.to_hex().as_str())
    }

    #[must_use]
    pub fn contains(&self, key: &CoverKey) -> bool {
        self.index().get(&self.path_for(key)).is_some()
    }

    #[must_use]
    pub fn freshness(&self, key: &CoverKey) -> Option<Freshness> {
        self.list();
        let entry = self.index().get(&self.path_for(key))?;
        Some(freshness_of(entry))
    }

    /// # Errors
    ///
    /// Returns [`CacheError::CoverArt`] when the file exists and cannot be
    /// read.
    pub fn read(&self, key: &CoverKey) -> Result<Option<StoredCover>, CacheError> {
        let Some(freshness) = self.freshness(key) else {
            return Ok(None);
        };
        let path = self.path_for(key);
        match fs::read(&path) {
            Ok(bytes) => Ok(Some(StoredCover { bytes, freshness })),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                self.index().remove(&path);
                Ok(None)
            }
            Err(error) => Err(error.into()),
        }
    }

    /// # Errors
    ///
    /// Returns [`CacheError::CoverArt`] when the cache folder cannot be
    /// created or the artwork cannot be read or written.
    #[tracing::instrument(skip_all, fields(server = %key.server, cover_art_id = %key.cover))]
    pub fn store(&self, key: &CoverKey, artwork: impl Read) -> Result<Option<PathBuf>, CacheError> {
        self.list();
        if self.index().is_signed_out(&key.server) {
            return Ok(None);
        }
        fs::create_dir_all(self.folder_of(&key.server))?;
        let path = self.path_for(key);
        let partial = partial_path(&path);
        let size = match write_and_rename(artwork, &partial, &path, Durability::LeftToTheSystem) {
            Ok(size) => size,
            Err(error) => {
                remove_if_present(&partial);
                return Err(error.into());
            }
        };
        let entry = Entry {
            size,
            checked: SystemTime::now(),
        };
        let evicted = {
            let mut index = self.index();
            if index.is_signed_out(&key.server) {
                drop(index);
                remove_if_present(&path);
                return Ok(None);
            }
            index.insert(path.clone(), entry);
            index.make_room(self.capacity, &path)
        };
        for cover in evicted {
            remove_if_present(&cover);
        }
        Ok(Some(path))
    }

    /// # Errors
    ///
    /// Returns [`CacheError::CoverArt`] when the date of the file cannot be
    /// changed.
    pub fn confirm(&self, key: &CoverKey) -> Result<(), CacheError> {
        let path = self.path_for(key);
        let now = SystemTime::now();
        File::options().write(true).open(&path)?.set_modified(now)?;
        self.index().confirm(&path, now);
        Ok(())
    }

    pub fn discard(&self, key: &CoverKey) {
        let path = self.path_for(key);
        self.index().remove(&path);
        remove_if_present(&path);
    }

    /// # Errors
    ///
    /// Returns [`CacheError::CoverArt`] when the covers of the server cannot
    /// be deleted.
    #[tracing::instrument(skip_all, fields(server = %server))]
    pub fn forget(&self, server: &ServerId) -> Result<(), CacheError> {
        self.list();
        let folder = self.folder_of(server);
        self.index().sign_out(server, &folder);
        match fs::remove_dir_all(&folder) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error.into()),
            Ok(()) | Err(_) => Ok(()),
        }
    }

    fn folder_of(&self, server: &ServerId) -> PathBuf {
        let name = blake3::hash(server.as_ref().as_bytes());
        self.root.join(name.to_hex().as_str())
    }

    fn index(&self) -> MutexGuard<'_, Index> {
        self.index.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn freshness_of(entry: Entry) -> Freshness {
    match entry.checked.elapsed() {
        Ok(age) if age < CHECK_INTERVAL => Freshness::Checked,
        Ok(_) | Err(_) => Freshness::Due,
    }
}

fn list_covers(root: &Path) -> io::Result<HashMap<PathBuf, Entry>> {
    let mut covers = HashMap::new();
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            list_server(&path, &mut covers)?;
        } else if is_from_an_earlier_version(&path) {
            remove_if_present(&path);
        }
    }
    Ok(covers)
}

fn list_server(folder: &Path, covers: &mut HashMap<PathBuf, Entry>) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().is_some_and(|it| it == PARTIAL_EXTENSION) {
            remove_if_present(&path);
            continue;
        }
        let metadata = entry.metadata()?;
        if metadata.is_file() {
            let checked = metadata.modified()?;
            let size = metadata.len();
            covers.insert(path, Entry { size, checked });
        }
    }
    Ok(())
}

fn is_from_an_earlier_version(path: &Path) -> bool {
    path.file_stem()
        .and_then(|name| name.to_str())
        .is_some_and(|name| blake3::Hash::from_hex(name).is_ok())
}

fn remove_if_present(path: &Path) {
    if let Err(error) = fs::remove_file(path)
        && error.kind() != io::ErrorKind::NotFound
    {
        tracing::warn!(%error, "could not delete a cover art file");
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
    durability: Durability,
) -> io::Result<u64> {
    let mut file = File::create(partial)?;
    let size = io::copy(&mut artwork, &mut file)?;
    if durability == Durability::Synced {
        file.sync_all()?;
    }
    drop(file);
    fs::rename(partial, path)?;
    Ok(size)
}

#[cfg(test)]
mod tests;
