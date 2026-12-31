use std::sync::Arc;
use std::time::{Duration, Instant};

use loom_cache::LyricsMatch;
use loom_domain::{LibraryItems, RankedResults, SearchQuery, TrackCount};
use loom_subsonic::{Page, PageError, SearchPages, SubsonicError};

use super::entries::Found;
use super::{PALETTE_COVER_AREA, Results};
use crate::background::Change;
use crate::shell::PageId;
use crate::shell::Shell;
use crate::{LyricsIndex, MusicLibrary};

pub(super) const SEARCH_DEBOUNCE: Duration = Duration::from_millis(250);

const ARTIST_RESULTS: u16 = 12;
const ALBUM_RESULTS: u16 = 24;
const TRACK_RESULTS: u16 = 50;
const LYRICS_RESULTS: usize = 20;
#[cfg(test)]
const CAPTURED_LATENCY: Duration = Duration::from_millis(12);
const PALETTE_DEBOUNCE_TASK: &str = "loom-palette-debounce";
pub(super) const PALETTE_SEARCH_TASK: &str = "loom-palette-search";
pub(super) const PALETTE_COUNT_TASK: &str = "loom-palette-count";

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

impl Shell {
    #[cfg(test)]
    pub(in crate::shell) fn capture_palette_search(&mut self, query: &str) {
        let mut tx = rune::Tx::default();
        self.open_command_palette(&mut tx);
        let Some(browser) = self.browser_mut() else {
            return;
        };
        browser.palette.input.replace_text(query);
        browser.palette.generation = browser.palette.generation.wrapping_add(1);
        let generation = browser.palette.generation;
        let Ok(query) = SearchQuery::try_from(query) else {
            return;
        };
        let Ok(pages) = search_pages() else {
            return;
        };
        let owner = browser.id;
        let searched = Searched {
            result: browser.library.search(&query, pages),
            lyrics: browser
                .lyrics
                .search(&query, LYRICS_RESULTS)
                .unwrap_or_default(),
            latency: CAPTURED_LATENCY,
        };
        self.finish_palette_search(owner, generation, query, searched);
    }

    pub(super) fn schedule_palette_search(&mut self) -> bool {
        let background = self.background.clone();
        let Some(browser) = self.browser_mut() else {
            return false;
        };
        browser.palette.generation = browser.palette.generation.wrapping_add(1);
        let generation = browser.palette.generation;
        let Some(query) = SearchQuery::try_from(browser.palette.input.text.as_str()).ok() else {
            browser.palette.pending = None;
            browser.palette.results = Results::Idle;
            browser.covers.hide(PALETTE_COVER_AREA);
            return false;
        };
        let pages = match search_pages() {
            Ok(pages) => pages,
            Err(error) => {
                tracing::error!(%error, "the search page sizes are invalid");
                return false;
            }
        };
        let owner = browser.id;
        let library = Arc::clone(&browser.library);
        let lyrics = Arc::clone(&browser.lyrics);
        match background.after(
            PALETTE_DEBOUNCE_TASK,
            SEARCH_DEBOUNCE,
            move |shell: &mut Shell, _| {
                shell.begin_palette_search(owner, generation, query, library, lyrics, pages)
            },
        ) {
            Ok(task) => browser.palette.pending = Some(task),
            Err(error) => tracing::warn!(%error, "could not schedule the palette search"),
        }
        true
    }

    fn begin_palette_search(
        &mut self,
        owner: PageId,
        generation: u64,
        query: SearchQuery,
        library: Arc<dyn MusicLibrary>,
        lyrics: Arc<dyn LyricsIndex>,
        pages: SearchPages,
    ) -> Change {
        let background = self.background.clone();
        let Some(browser) = self.browser_owned_mut(owner) else {
            return Change::Silent;
        };
        if browser.palette.generation != generation {
            return Change::Silent;
        }
        let visible = matches!(browser.palette.results, Results::Idle | Results::Failed);
        if visible {
            browser.palette.results = Results::Searching;
        }
        let requested = query.clone();
        let searched = background.run(
            PALETTE_SEARCH_TASK,
            move || {
                let started = Instant::now();
                let result = library.search(&requested, pages);
                let latency = started.elapsed();
                let lyrics = lyrics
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
            },
            move |shell, searched, _| {
                shell.finish_palette_search(owner, generation, query, searched)
            },
        );
        match searched {
            Ok(task) => browser.palette.pending = Some(task),
            Err(error) => tracing::warn!(%error, "could not schedule the palette search"),
        }
        if visible {
            Change::Visible
        } else {
            Change::Silent
        }
    }

    pub(super) fn finish_palette_search(
        &mut self,
        owner: PageId,
        generation: u64,
        query: SearchQuery,
        searched: Searched,
    ) -> Change {
        let Some(browser) = self.browser_owned_mut(owner) else {
            return Change::Silent;
        };
        if browser.palette.generation != generation {
            tracing::debug!("dropped results for a query the palette no longer shows");
            return Change::Silent;
        }
        let change = match searched.result {
            Ok(items) => {
                let found = Found {
                    ranked: RankedResults::new(items, &query),
                    lyrics: searched.lyrics,
                };
                let changed = match &browser.palette.results {
                    Results::Ready {
                        query: old_query,
                        found: old_found,
                    } => old_query != &query || old_found != &found,
                    Results::Idle | Results::Searching | Results::Failed => true,
                } || browser.palette.latency != Some(searched.latency);
                let previous_selected = browser.palette.selected;
                browser.palette.results = Results::Ready { query, found };
                browser.palette.latency = Some(searched.latency);
                browser.palette.clamp_selection();
                if changed || browser.palette.selected != previous_selected {
                    Change::Visible
                } else {
                    Change::Silent
                }
            }
            Err(error) => {
                tracing::warn!(%error, "the search failed");
                match browser.palette.results {
                    Results::Ready { .. } | Results::Failed => return Change::Silent,
                    Results::Idle | Results::Searching => {
                        browser.palette.results = Results::Failed;
                        Change::Visible
                    }
                }
            }
        };
        self.sync_palette_covers();
        change
    }

    pub(super) fn load_palette_track_count(&mut self) {
        let background = self.background.clone();
        let Some(browser) = self.browser_mut() else {
            return;
        };
        if browser.palette.track_count_requested {
            return;
        }
        browser.palette.track_count_requested = true;
        let owner = browser.id;
        let library = Arc::clone(&browser.library);
        let scheduled = background.run(
            PALETTE_COUNT_TASK,
            move || library.track_count(),
            move |shell, result, _| shell.finish_palette_track_count(owner, result),
        );
        match scheduled {
            Ok(task) => browser.palette.counting = Some(task),
            Err(error) => tracing::warn!(%error, "could not schedule the track count"),
        }
    }

    fn finish_palette_track_count(
        &mut self,
        owner: PageId,
        result: Result<Option<TrackCount>, SubsonicError>,
    ) -> Change {
        let Some(browser) = self.browser_owned_mut(owner) else {
            return Change::Silent;
        };
        let count = result
            .inspect_err(|error| {
                tracing::debug!(%error, "the server does not report its track count");
            })
            .unwrap_or_default();
        let changed = browser.palette.open && browser.palette.track_count != count;
        browser.palette.track_count = count;
        if changed {
            Change::Visible
        } else {
            Change::Silent
        }
    }
}

#[cfg(test)]
mod tests;
