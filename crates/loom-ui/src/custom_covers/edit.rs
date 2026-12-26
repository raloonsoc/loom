use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use loom_domain::PlaylistId;
use rune::{Image, ImageCache};

use crate::cover_cache::format::decode;
use crate::{PlaylistCovers, Task};

use super::{CoverRejected, MAX_COVER_BYTES};

const FILE_READ_LIMIT: u64 = MAX_COVER_BYTES as u64 + 1;

#[derive(Default)]
pub(super) enum Saved {
    #[default]
    Unloaded,
    Loaded(Option<Image>),
}

pub(super) struct PendingEdit {
    pub(super) sequence: u64,
    pub(super) store: Arc<dyn PlaylistCovers>,
    pub(super) edit: Edit,
}

pub(super) struct PreparedCover {
    pub(super) image: Image,
    bytes: Arc<[u8]>,
}

pub(super) enum Edit {
    Preparing { _task: Task },
    Save(PreparedCover),
    Reset,
}

impl Edit {
    pub(super) fn write(&self) -> Option<Write> {
        match self {
            Self::Preparing { .. } => None,
            Self::Save(cover) => Some(Write::Save(Arc::clone(&cover.bytes))),
            Self::Reset => Some(Write::Reset),
        }
    }
}

pub(super) enum Write {
    Save(Arc<[u8]>),
    Reset,
}

impl Write {
    #[tracing::instrument(skip_all, fields(playlist_id = %playlist))]
    pub(super) fn persist(self, store: &dyn PlaylistCovers, playlist: &PlaylistId) -> bool {
        let result = match self {
            Self::Save(bytes) => store.save(playlist, &bytes),
            Self::Reset => store.remove(playlist),
        };
        match result {
            Ok(()) => true,
            Err(error) => {
                tracing::warn!(%error, "could not write the playlist cover");
                false
            }
        }
    }
}

pub(super) enum Input {
    File(PathBuf),
    Bytes(Vec<u8>),
}

impl Input {
    pub(super) fn launch_rejection(&self) -> CoverRejected {
        match self {
            Self::File(_) => CoverRejected::Unreadable,
            Self::Bytes(_) => CoverRejected::NotSaved,
        }
    }

    pub(super) fn prepare(self, images: &ImageCache) -> Result<PreparedCover, CoverRejected> {
        let bytes = match self {
            Self::File(path) => read(&path)?,
            Self::Bytes(bytes) => bytes,
        };
        if bytes.len() > MAX_COVER_BYTES {
            return Err(CoverRejected::TooLarge);
        }
        let bytes: Arc<[u8]> = bytes.into();
        let image = decode(images, Arc::clone(&bytes)).ok_or(CoverRejected::NotAnImage)?;
        Ok(PreparedCover { image, bytes })
    }
}

#[tracing::instrument(skip_all)]
fn read(path: &Path) -> Result<Vec<u8>, CoverRejected> {
    let mut bytes = Vec::new();
    if let Err(error) =
        File::open(path).and_then(|file| file.take(FILE_READ_LIMIT).read_to_end(&mut bytes))
    {
        tracing::warn!(kind = ?error.kind(), "could not read the chosen playlist cover");
        return Err(CoverRejected::Unreadable);
    }
    Ok(bytes)
}
