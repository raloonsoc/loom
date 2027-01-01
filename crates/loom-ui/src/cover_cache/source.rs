use std::num::NonZeroU32;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use loom_cache::Freshness;
use loom_domain::CoverArtId;
use loom_subsonic::SubsonicError;
use rune::{Image, ImageCache, ImageLimits};

use super::encoded::EncodedCovers;
use super::format::decode_within;
use super::on_screen;
use super::size::{LARGE_SIDE, SizedCover};
use crate::kept_covers::KeptCovers;

const ENCODED_BUDGET: usize = 64 * 1024 * 1024;
const ENCODED_BUDGET_OVER_DISK: usize = 8 * 1024 * 1024;

pub(super) type CoverServer =
    dyn Fn(&CoverArtId, NonZeroU32) -> Result<Vec<u8>, SubsonicError> + Send + Sync;

pub(super) enum Loaded {
    Ready { image: Image, freshness: Freshness },
    NotKept,
    Failed,
}

pub(super) enum Checked {
    Same,
    Changed(Image),
    Failed,
}

#[derive(Clone)]
pub(super) struct CoverSource {
    server: Arc<CoverServer>,
    kept: Option<KeptCovers>,
    encoded: Arc<Mutex<EncodedCovers>>,
    images: Arc<ImageCache>,
}

impl CoverSource {
    pub(super) fn new(
        server: Arc<CoverServer>,
        kept: Option<KeptCovers>,
        images: Arc<ImageCache>,
    ) -> Self {
        let budget = if kept.is_some() {
            ENCODED_BUDGET_OVER_DISK
        } else {
            ENCODED_BUDGET
        };
        Self {
            server,
            kept,
            encoded: Arc::new(Mutex::new(EncodedCovers::new(budget))),
            images,
        }
    }

    pub(super) fn is_here(&self, cover: &SizedCover) -> bool {
        self.encoded().contains(cover)
            || self
                .kept
                .as_ref()
                .is_some_and(|kept| kept.contains(&cover.id, cover.size.requested()))
    }

    pub(super) fn load_from_here(&self, cover: &SizedCover) -> Loaded {
        let side = cover.size.requested();
        let in_memory = self.encoded().get(cover);
        if let Some(bytes) = in_memory {
            return self
                .decode(bytes)
                .map_or(Loaded::Failed, |image| Loaded::Ready {
                    image,
                    freshness: Freshness::Checked,
                });
        }
        let Some(kept) = &self.kept else {
            return Loaded::NotKept;
        };
        let Some(stored) = kept.read(&cover.id, side) else {
            return Loaded::NotKept;
        };
        let bytes: Arc<[u8]> = Arc::from(stored.bytes);
        let Some(image) = self.decode(Arc::clone(&bytes)) else {
            tracing::warn!(cover_art_id = %cover.id, "a kept cover is damaged");
            kept.discard(&cover.id, side);
            return Loaded::NotKept;
        };
        self.encoded().insert(cover, bytes);
        Loaded::Ready {
            image,
            freshness: stored.freshness,
        }
    }

    pub(super) fn download(&self, cover: &SizedCover) -> Loaded {
        self.fetch(cover)
            .and_then(|bytes| self.keep(cover, bytes))
            .map_or(Loaded::Failed, |image| Loaded::Ready {
                image,
                freshness: Freshness::Checked,
            })
    }

    pub(super) fn check(&self, cover: &SizedCover) -> Checked {
        let Some(bytes) = self.fetch(cover) else {
            return Checked::Failed;
        };
        if let Some(kept) = &self.kept {
            let side = cover.size.requested();
            let same = kept
                .read(&cover.id, side)
                .is_some_and(|stored| stored.bytes == *bytes);
            if same {
                kept.confirm(&cover.id, side);
                return Checked::Same;
            }
        }
        self.keep(cover, bytes)
            .map_or(Checked::Failed, Checked::Changed)
    }

    fn keep(&self, cover: &SizedCover, bytes: Arc<[u8]>) -> Option<Image> {
        let image = self.decode(Arc::clone(&bytes))?;
        if let Some(kept) = &self.kept {
            kept.keep(&cover.id, cover.size.requested(), &bytes);
        }
        self.encoded().insert(cover, bytes);
        Some(image)
    }

    pub(super) fn decode_to_read(&self, cover: &SizedCover) -> Option<Image> {
        let side = cover.size.requested();
        let in_memory = self.encoded().get(cover);
        let bytes = in_memory
            .or_else(|| Some(Arc::from(self.kept.as_ref()?.read(&cover.id, side)?.bytes)))
            .or_else(|| self.fetch(cover))?;
        decode_within(&self.images, bytes, LARGE_SIDE, ImageLimits::new())
    }

    fn decode(&self, bytes: Arc<[u8]>) -> Option<Image> {
        decode_within(&self.images, bytes, LARGE_SIDE, on_screen::limits())
    }

    #[tracing::instrument(skip_all, fields(cover_art_id = %cover.id, size = ?cover.size))]
    fn fetch(&self, cover: &SizedCover) -> Option<Arc<[u8]>> {
        match (self.server)(&cover.id, cover.size.requested()) {
            Ok(bytes) => Some(Arc::from(bytes)),
            Err(error) => {
                tracing::debug!(%error, "cover art unavailable");
                None
            }
        }
    }

    fn encoded(&self) -> MutexGuard<'_, EncodedCovers> {
        self.encoded.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
