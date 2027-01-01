use std::fs;
use std::io;
use std::path::PathBuf;

use loom_domain::{PlaylistId, ServerId};

use crate::cover_art_store::{Durability, partial_path, write_and_rename};

const KEY_SEPARATOR: &[u8] = &[0];

pub(crate) struct PlaylistFiles {
    root: PathBuf,
}

impl PlaylistFiles {
    pub(crate) fn new(root: PathBuf) -> Self {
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

    pub(crate) fn save(
        &self,
        server: &ServerId,
        playlist: &PlaylistId,
        contents: &[u8],
    ) -> io::Result<()> {
        fs::create_dir_all(&self.root)?;
        let path = self.path_for(server, playlist);
        let partial = partial_path(&path);
        if let Err(error) = write_and_rename(contents, &partial, &path, Durability::Synced) {
            if let Err(cleanup) = fs::remove_file(&partial)
                && cleanup.kind() != io::ErrorKind::NotFound
            {
                tracing::warn!(error = %cleanup, "could not remove a partial playlist file");
            }
            return Err(error);
        }
        Ok(())
    }

    pub(crate) fn load(
        &self,
        server: &ServerId,
        playlist: &PlaylistId,
    ) -> io::Result<Option<Vec<u8>>> {
        match fs::read(self.path_for(server, playlist)) {
            Ok(contents) => Ok(Some(contents)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    pub(crate) fn remove(&self, server: &ServerId, playlist: &PlaylistId) -> io::Result<()> {
        match fs::remove_file(self.path_for(server, playlist)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            Ok(()) | Err(_) => Ok(()),
        }
    }
}
