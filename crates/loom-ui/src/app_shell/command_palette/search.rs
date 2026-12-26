use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{AppContext, Context};
use loom_cache::LyricsMatch;
use loom_domain::{LibraryItems, RankedResults, SearchQuery};
use loom_subsonic::{Page, PageError, SearchPages, SubsonicError};

use super::entries::Found;
use super::{CommandPalette, Results};

pub(super) const SEARCH_DEBOUNCE: Duration = Duration::from_millis(250);

const ARTIST_RESULTS: u16 = 12;
const ALBUM_RESULTS: u16 = 24;
const TRACK_RESULTS: u16 = 50;
const LYRICS_RESULTS: usize = 20;

pub(super) struct Searched {
    pub(super) result: Result<LibraryItems, SubsonicError>,
    pub(super) lyrics: Vec<LyricsMatch>,
    pub(super) latency: Duration,
}

fn search_pages() -> Result<SearchPages, PageError> {
    Ok(SearchPages {
        artists: Page::new(ARTIST_RESULTS, 0)?,
        albums: Page::new(ALBUM_RESULTS, 0)?,
        tracks: Page::new(TRACK_RESULTS, 0)?,
    })
}

impl CommandPalette {
    pub(super) fn schedule_search(&mut self, cx: &mut Context<Self>) {
        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;
        let Some(query) = self.current_query(cx) else {
            self.pending = None;
            self.results = Results::Idle;
            cx.notify();
            return;
        };
        let pages = match search_pages() {
            Ok(pages) => pages,
            Err(error) => {
                tracing::error!(%error, "the search page sizes are invalid");
                return;
            }
        };
        let library = Arc::clone(&self.services.library);
        let index = Arc::clone(&self.services.lyrics);
        self.pending = Some(cx.spawn(async move |palette, cx| {
            cx.background_executor().timer(SEARCH_DEBOUNCE).await;
            if palette.update(cx, Self::show_searching).is_err() {
                return;
            }
            let requested = query.clone();
            let clock = cx.background_executor().clone();
            let searched = cx
                .background_spawn(async move {
                    let started = clock.now();
                    let result = library.search(&requested, pages);
                    let latency = clock.now().duration_since(started);
                    let lyrics = index
                        .search(&requested, LYRICS_RESULTS)
                        .inspect_err(|error| {
                            tracing::warn!(%error, "could not search the kept lyrics");
                        })
                        .unwrap_or_default();
                    Searched {
                        result,
                        lyrics,
                        latency,
                    }
                })
                .await;
            if palette
                .update(cx, |palette, cx| {
                    palette.finish_search(generation, query, searched, cx);
                })
                .is_err()
            {
                tracing::debug!("the command palette closed before the results arrived");
            }
        }));
    }

    fn show_searching(&mut self, cx: &mut Context<Self>) {
        if matches!(self.results, Results::Idle | Results::Failed) {
            self.results = Results::Searching;
            cx.notify();
        }
    }

    pub(super) fn finish_search(
        &mut self,
        generation: u64,
        query: SearchQuery,
        searched: Searched,
        cx: &mut Context<Self>,
    ) {
        if generation != self.generation {
            tracing::debug!("dropped results for a query the palette no longer shows");
            return;
        }
        match searched.result {
            Ok(items) => {
                let found = Found {
                    ranked: RankedResults::new(items, &query),
                    lyrics: searched.lyrics,
                };
                self.results = Results::Ready { query, found };
                self.latency = Some(searched.latency);
                self.clamp_selection();
            }
            Err(error) => {
                tracing::warn!(%error, "the search failed");
                if !matches!(self.results, Results::Ready { .. }) {
                    self.results = Results::Failed;
                }
            }
        }
        cx.notify();
    }

    pub(super) fn load_track_count(&mut self, cx: &mut Context<Self>) {
        if self.track_count_requested {
            return;
        }
        self.track_count_requested = true;
        let library = Arc::clone(&self.services.library);
        self.counting = Some(cx.spawn(async move |palette, cx| {
            let result = cx
                .background_spawn(async move { library.track_count() })
                .await;
            let count = result
                .inspect_err(|error| {
                    tracing::debug!(%error, "the server does not report its track count");
                })
                .unwrap_or_default();
            if palette
                .update(cx, |palette, cx| {
                    palette.track_count = count;
                    cx.notify();
                })
                .is_err()
            {
                tracing::debug!("the command palette closed before the track count arrived");
            }
        }));
    }
}
