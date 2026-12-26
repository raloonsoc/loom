mod colors;
mod format;

use std::collections::HashMap;
use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{AppContext, Context, Image, Rgba, SvgRenderer};
use loom_domain::CoverArtId;

use crate::music_library::MusicLibrary;
use colors::dominant_colors;
pub(super) use format::image_from_bytes;

const COVER_FETCH_SIZE: NonZeroU32 = NonZeroU32::new(400).unwrap();

const FIRST_FRAME: usize = 0;

const COVER_RETRY_DELAY: Duration = Duration::from_secs(30);

pub(super) use colors::MOST_COLORS;

#[derive(Debug, Clone, PartialEq)]
pub(super) struct CoverColors {
    primary: Rgba,
    all: Arc<[Rgba]>,
}

impl CoverColors {
    fn new(colors: Vec<Rgba>) -> Option<Self> {
        let primary = *colors.first()?;
        Some(Self {
            primary,
            all: colors.into(),
        })
    }

    pub(super) fn primary(&self) -> Rgba {
        self.primary
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = Rgba> + Clone + '_ {
        self.all.iter().copied()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum CoverTint {
    Pending,
    Missing,
    Ready(CoverColors),
}

enum Colors {
    Extracting,
    Extracted(Option<CoverColors>),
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
            let missing = matches!(cover, Cover::Unavailable);
            if cache
                .update(cx, |cache, cx| {
                    cache.covers.insert(id.clone(), cover);
                    cx.notify();
                })
                .is_err()
            {
                tracing::debug!("the cover cache closed before a cover arrived");
                return;
            }
            if !missing {
                return;
            }
            cx.background_executor().timer(COVER_RETRY_DELAY).await;
            if cache
                .update(cx, |cache, cx| cache.forget_missing(&id, cx))
                .is_err()
            {
                tracing::debug!("the cover cache closed before a missing cover could be retried");
            }
        })
        .detach();

        None
    }

    fn forget_missing(&mut self, id: &CoverArtId, cx: &mut Context<Self>) {
        if !matches!(self.covers.get(id), Some(Cover::Unavailable)) {
            return;
        }
        self.covers.remove(id);
        cx.notify();
    }

    pub(super) fn colors(&mut self, id: &CoverArtId, cx: &mut Context<Self>) -> CoverTint {
        match self.colors.get(id) {
            Some(Colors::Extracted(Some(colors))) => return CoverTint::Ready(colors.clone()),
            Some(Colors::Extracted(None)) => return CoverTint::Missing,
            Some(Colors::Extracting) => return CoverTint::Pending,
            None => {}
        }
        if matches!(self.covers.get(id), Some(Cover::Unavailable)) {
            return CoverTint::Missing;
        }
        let Some(image) = self.cover(id, cx) else {
            return CoverTint::Pending;
        };

        self.colors.insert(id.clone(), Colors::Extracting);
        let renderer = cx.svg_renderer();
        let id = id.clone();
        cx.spawn(async move |cache, cx| {
            let colors = cx
                .background_spawn(async move { extract_colors(&image, renderer) })
                .await;
            if cache
                .update(cx, |cache, cx| {
                    cache.colors.insert(id, Colors::Extracted(colors));
                    cx.notify();
                })
                .is_err()
            {
                tracing::debug!("the cover cache closed before a cover's colours arrived");
            }
        })
        .detach();
        CoverTint::Pending
    }
}

fn extract_colors(image: &Image, renderer: SvgRenderer) -> Option<CoverColors> {
    match image.to_image_data(renderer) {
        Ok(decoded) => decoded.as_bytes(FIRST_FRAME).and_then(dominant_colors),
        Err(error) => {
            tracing::debug!(%error, "cover could not be decoded for its colours");
            None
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
    const BEFORE_RETRY: Duration = COVER_RETRY_DELAY.saturating_sub(Duration::from_secs(1));

    fn cover_of(cache: &Entity<CoverCache>, cx: &mut TestAppContext) -> Option<Arc<Image>> {
        let id = CoverArtId::try_from(COVER).ok()?;
        let cover = cache.update(cx, |cache, cx| cache.cover(&id, cx));
        cx.run_until_parked();
        cover
    }

    fn cache_over(library: &Arc<FakeLibrary>, cx: &mut TestAppContext) -> Entity<CoverCache> {
        let library: Arc<dyn MusicLibrary> = Arc::<FakeLibrary>::clone(library);
        cx.new(|_| CoverCache::new(library))
    }

    fn fetches_of(library: &FakeLibrary) -> usize {
        library.cover_fetches().values().sum()
    }

    fn colors_of(cache: &Entity<CoverCache>, cx: &mut TestAppContext) -> Option<CoverColors> {
        let id = CoverArtId::try_from(COVER).ok()?;
        let tint = cache.update(cx, |cache, cx| cache.colors(&id, cx));
        cx.run_until_parked();
        match tint {
            CoverTint::Ready(colors) => Some(colors),
            CoverTint::Pending | CoverTint::Missing => None,
        }
    }

    #[gpui::test]
    fn a_cover_s_colours_arrive_once_it_has_loaded(cx: &mut TestAppContext) {
        let library: Arc<dyn MusicLibrary> = Arc::new(FakeLibrary::with_albums(1));
        let cache = cx.new(|_| CoverCache::new(library));

        let colors = (0..LOAD_STEPS).find_map(|_| colors_of(&cache, cx));

        assert_eq!(
            colors.iter().flat_map(CoverColors::iter).count(),
            1,
            "the one-pixel cover's colour is extracted and cached"
        );
    }

    #[gpui::test]
    fn a_missing_cover_is_shown_once_the_server_serves_it_after_the_retry_delay(
        cx: &mut TestAppContext,
    ) {
        let library = Arc::new(FakeLibrary::covers_missing_for(1));
        let cache = cache_over(&library, cx);
        assert!(
            cover_of(&cache, cx).is_none(),
            "the first request finds no cover"
        );

        cx.executor().advance_clock(COVER_RETRY_DELAY);
        cx.run_until_parked();
        let shown = (0..LOAD_STEPS).find_map(|_| cover_of(&cache, cx));

        assert!(shown.is_some(), "the cover is requested again and shown");
    }

    #[gpui::test]
    fn a_missing_cover_is_not_requested_again_before_the_retry_delay(cx: &mut TestAppContext) {
        let library = Arc::new(FakeLibrary::covers_missing_for(1));
        let cache = cache_over(&library, cx);

        for _ in 0..LOAD_STEPS {
            assert!(cover_of(&cache, cx).is_none());
        }
        cx.executor().advance_clock(BEFORE_RETRY);
        for _ in 0..LOAD_STEPS {
            assert!(cover_of(&cache, cx).is_none());
        }

        assert_eq!(fetches_of(&library), 1, "the server is asked once");
    }
}

#[cfg(test)]
#[path = "cover_cache/parity.rs"]
mod parity;
