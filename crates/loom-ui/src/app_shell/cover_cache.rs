mod format;

use std::collections::HashMap;
use std::num::NonZeroU32;
use std::sync::Arc;

use gpui_kit::{AppContext, Context, Image};
use loom_domain::CoverArtId;

use crate::music_library::MusicLibrary;
pub(super) use format::image_from_bytes;

const COVER_FETCH_SIZE: NonZeroU32 = NonZeroU32::new(400).unwrap();

enum Cover {
    Loading,
    Ready(Arc<Image>),
    Unavailable,
}

pub(super) struct CoverCache {
    library: Arc<dyn MusicLibrary>,
    covers: HashMap<CoverArtId, Cover>,
}

impl CoverCache {
    pub(super) fn new(library: Arc<dyn MusicLibrary>) -> Self {
        Self {
            library,
            covers: HashMap::new(),
        }
    }

    pub(super) fn cover(&mut self, id: &CoverArtId, cx: &mut Context<Self>) -> Option<Arc<Image>> {
        match self.covers.get(id) {
            Some(Cover::Ready(image)) => return Some(Arc::clone(image)),
            Some(Cover::Loading | Cover::Unavailable) => return None,
            None => {}
        }

        self.covers.insert(id.clone(), Cover::Loading);
        let library = Arc::clone(&self.library);
        let id = id.clone();
        cx.spawn(async move |cache, cx| {
            let fetch_id = id.clone();
            let cover = cx
                .background_spawn(async move { fetch(library.as_ref(), &fetch_id) })
                .await;
            if cache
                .update(cx, |cache, cx| {
                    cache.covers.insert(id, cover);
                    cx.notify();
                })
                .is_err()
            {
                tracing::debug!("the cover cache closed before a cover arrived");
            }
        })
        .detach();

        None
    }
}

fn fetch(library: &dyn MusicLibrary, id: &CoverArtId) -> Cover {
    match library.cover_art(id, COVER_FETCH_SIZE) {
        Ok(bytes) => image_from_bytes(bytes)
            .map_or(Cover::Unavailable, |image| Cover::Ready(Arc::new(image))),
        Err(error) => {
            tracing::debug!(%error, cover_art_id = %id, "cover art unavailable");
            Cover::Unavailable
        }
    }
}
