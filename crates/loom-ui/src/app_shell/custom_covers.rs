use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::{AppContext, Context, EventEmitter, Image};
use loom_domain::PlaylistId;

use super::cover_cache::image_from_bytes;
use crate::playlist_covers::PlaylistCovers;

const MAX_COVER_BYTES: usize = 10 * 1024 * 1024;
const NOT_AN_IMAGE: &str = "That file isn't a JPEG, PNG, GIF or WebP image.";
const TOO_LARGE: &str = "That image is larger than 10 MB.";
const UNREADABLE: &str = "Couldn't read that file.";
const NOT_SAVED: &str = "Couldn't save the playlist cover on this device.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct CoverRejected(pub(super) &'static str);

enum CustomCover {
    Loading,
    Ready(Arc<Image>),
    Absent,
}

pub(super) struct CustomCovers {
    store: Arc<dyn PlaylistCovers>,
    covers: HashMap<PlaylistId, CustomCover>,
}

impl EventEmitter<CoverRejected> for CustomCovers {}

impl CustomCovers {
    pub(super) fn new(store: Arc<dyn PlaylistCovers>) -> Self {
        Self {
            store,
            covers: HashMap::new(),
        }
    }

    pub(super) fn cover(
        &mut self,
        playlist: &PlaylistId,
        cx: &mut Context<Self>,
    ) -> Option<Arc<Image>> {
        match self.covers.get(playlist) {
            Some(CustomCover::Ready(image)) => return Some(Arc::clone(image)),
            Some(CustomCover::Loading | CustomCover::Absent) => return None,
            None => {}
        }
        self.covers.insert(playlist.clone(), CustomCover::Loading);
        let (store, playlist) = (Arc::clone(&self.store), playlist.clone());
        cx.spawn(async move |covers, cx| {
            let id = playlist.clone();
            let cover = cx
                .background_spawn(async move { load(store.as_ref(), &id) })
                .await;
            let shown = covers.update(cx, |covers, cx| {
                covers.covers.insert(playlist, cover);
                cx.notify();
            });
            if shown.is_err() {
                tracing::debug!("the playlist covers closed before a cover loaded");
            }
        })
        .detach();
        None
    }

    pub(super) fn has_custom(&self, playlist: &PlaylistId) -> bool {
        matches!(self.covers.get(playlist), Some(CustomCover::Ready(_)))
    }

    pub(super) fn choose_file(playlist: PlaylistId, path: PathBuf, cx: &mut Context<Self>) {
        cx.spawn(async move |covers, cx| {
            let read = cx
                .background_spawn(async move { std::fs::read(path) })
                .await;
            let applied = covers.update(cx, |covers, cx| match read {
                Ok(image) => covers.apply(playlist, image, cx),
                Err(error) => {
                    tracing::warn!(%error, "could not read the chosen playlist cover");
                    cx.emit(CoverRejected(UNREADABLE));
                }
            });
            if applied.is_err() {
                tracing::debug!("the playlist covers closed before the file was read");
            }
        })
        .detach();
    }

    pub(super) fn apply(&mut self, playlist: PlaylistId, image: Vec<u8>, cx: &mut Context<Self>) {
        if image.len() > MAX_COVER_BYTES {
            cx.emit(CoverRejected(TOO_LARGE));
            return;
        }
        let Some(shown) = image_from_bytes(image.clone()) else {
            cx.emit(CoverRejected(NOT_AN_IMAGE));
            return;
        };
        let previous = self
            .covers
            .insert(playlist.clone(), CustomCover::Ready(Arc::new(shown)));
        cx.notify();
        let store = Arc::clone(&self.store);
        cx.spawn(async move |covers, cx| {
            let id = playlist.clone();
            let saved = cx
                .background_spawn(async move { store.save(&id, &image) })
                .await;
            let Err(error) = saved else {
                return;
            };
            tracing::warn!(%error, "could not save the playlist cover");
            let restored = covers.update(cx, |covers, cx| {
                match previous {
                    Some(previous) => covers.covers.insert(playlist, previous),
                    None => covers.covers.remove(&playlist),
                };
                cx.emit(CoverRejected(NOT_SAVED));
                cx.notify();
            });
            if restored.is_err() {
                tracing::debug!("the playlist covers closed before the cover was saved");
            }
        })
        .detach();
    }

    pub(super) fn reset(&mut self, playlist: PlaylistId, cx: &mut Context<Self>) {
        self.covers.insert(playlist.clone(), CustomCover::Absent);
        cx.notify();
        let store = Arc::clone(&self.store);
        cx.background_spawn(async move {
            if let Err(error) = store.remove(&playlist) {
                tracing::warn!(%error, "could not remove the playlist cover");
            }
        })
        .detach();
    }
}

fn load(store: &dyn PlaylistCovers, playlist: &PlaylistId) -> CustomCover {
    match store.load(playlist) {
        Ok(Some(image)) => image_from_bytes(image).map_or_else(
            || {
                tracing::warn!("ignoring a saved playlist cover that is not an image");
                CustomCover::Absent
            },
            |image| CustomCover::Ready(Arc::new(image)),
        ),
        Ok(None) => CustomCover::Absent,
        Err(error) => {
            tracing::warn!(%error, "could not read the saved playlist cover");
            CustomCover::Absent
        }
    }
}
