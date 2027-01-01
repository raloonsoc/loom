use std::num::NonZeroU32;
use std::sync::Arc;

use loom_cache::{CoverArtStore, CoverKey, StoredCover};
use loom_domain::{CoverArtId, ServerId};

#[derive(Clone)]
pub struct KeptCovers {
    store: Arc<CoverArtStore>,
    server: ServerId,
}

impl KeptCovers {
    #[must_use]
    pub fn open(store: Arc<CoverArtStore>, server: ServerId) -> Self {
        store.list();
        Self { store, server }
    }

    pub(crate) fn contains(&self, cover: &CoverArtId, side: NonZeroU32) -> bool {
        self.store.contains(&self.key(cover, side))
    }

    pub(crate) fn read(&self, cover: &CoverArtId, side: NonZeroU32) -> Option<StoredCover> {
        self.store
            .read(&self.key(cover, side))
            .inspect_err(|error| tracing::warn!(%error, "could not read a kept cover"))
            .ok()
            .flatten()
    }

    pub(crate) fn keep(&self, cover: &CoverArtId, side: NonZeroU32, bytes: &[u8]) {
        if let Err(error) = self.store.store(&self.key(cover, side), bytes) {
            tracing::warn!(%error, "could not keep a cover on this computer");
        }
    }

    pub(crate) fn confirm(&self, cover: &CoverArtId, side: NonZeroU32) {
        if let Err(error) = self.store.confirm(&self.key(cover, side)) {
            tracing::warn!(%error, "could not write down that a cover is the same");
        }
    }

    pub(crate) fn discard(&self, cover: &CoverArtId, side: NonZeroU32) {
        self.store.discard(&self.key(cover, side));
    }

    fn key(&self, cover: &CoverArtId, side: NonZeroU32) -> CoverKey {
        CoverKey {
            server: self.server.clone(),
            cover: cover.clone(),
            side,
        }
    }
}
