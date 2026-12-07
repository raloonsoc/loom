mod colors;
mod format;

use std::collections::HashMap;
use std::num::NonZeroU32;
use std::sync::Arc;

use gpui_kit::{AppContext, Context, Image, Rgba, SvgRenderer};
use loom_domain::CoverArtId;

use crate::music_library::MusicLibrary;
use colors::dominant_colors;
pub(super) use format::image_from_bytes;

const COVER_FETCH_SIZE: NonZeroU32 = NonZeroU32::new(400).unwrap();

const FIRST_FRAME: usize = 0;

pub(super) type CoverColors = Arc<[Rgba]>;

enum Colors {
    Extracting,
    Ready(CoverColors),
}

enum Cover {
    Loading,
    Ready(Arc<Image>),
    Unavailable,
}

pub(super) struct CoverCache {
    library: Arc<dyn MusicLibrary>,
    covers: HashMap<CoverArtId, Cover>,
    colors: HashMap<CoverArtId, Colors>,
}

impl CoverCache {
    pub(super) fn new(library: Arc<dyn MusicLibrary>) -> Self {
        Self {
            library,
            covers: HashMap::new(),
            colors: HashMap::new(),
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

    pub(super) fn colors(
        &mut self,
        id: &CoverArtId,
        cx: &mut Context<Self>,
    ) -> Option<CoverColors> {
        match self.colors.get(id) {
            Some(Colors::Ready(colors)) => return Some(Arc::clone(colors)),
            Some(Colors::Extracting) => return None,
            None => {}
        }
        let image = self.cover(id, cx)?;

        self.colors.insert(id.clone(), Colors::Extracting);
        let renderer = cx.svg_renderer();
        let id = id.clone();
        cx.spawn(async move |cache, cx| {
            let colors = cx
                .background_spawn(async move { extract_colors(&image, renderer) })
                .await;
            if cache
                .update(cx, |cache, cx| {
                    cache.colors.insert(id, Colors::Ready(colors));
                    cx.notify();
                })
                .is_err()
            {
                tracing::debug!("the cover cache closed before a cover's colours arrived");
            }
        })
        .detach();
        None
    }
}

fn extract_colors(image: &Image, renderer: SvgRenderer) -> CoverColors {
    match image.to_image_data(renderer) {
        Ok(decoded) => decoded
            .as_bytes(FIRST_FRAME)
            .map(dominant_colors)
            .unwrap_or_default()
            .into(),
        Err(error) => {
            tracing::debug!(%error, "cover could not be decoded for its colours");
            CoverColors::from([])
        }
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

#[cfg(test)]
mod tests {
    use gpui_kit as gpui;

    use gpui_kit::{AppContext, Entity, TestAppContext};

    use super::*;
    use crate::app_shell::test_support::FakeLibrary;

    const COVER: &str = "al-1";
    const LOAD_STEPS: usize = 3;

    fn colors_of(cache: &Entity<CoverCache>, cx: &mut TestAppContext) -> Option<CoverColors> {
        let id = CoverArtId::try_from(COVER).ok()?;
        let colors = cache.update(cx, |cache, cx| cache.colors(&id, cx));
        cx.run_until_parked();
        colors
    }

    #[gpui::test]
    fn a_cover_s_colours_arrive_once_it_has_loaded(cx: &mut TestAppContext) {
        let library: Arc<dyn MusicLibrary> = Arc::new(FakeLibrary::with_albums(1));
        let cache = cx.new(|_| CoverCache::new(library));

        let colors = (0..LOAD_STEPS).find_map(|_| colors_of(&cache, cx));

        assert!(colors.is_some(), "the colours are extracted and cached");
    }
}
