mod view;

use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{
    App, AppContext, Context, Entity, EventEmitter, FocusHandle, Subscription, Task, Window,
};
use loom_domain::{AlbumId, ArtistId, LibraryItems, SearchQuery};
use loom_subsonic::{Page, PageError, SearchPages, SubsonicError};

use super::album_grid::OpenAlbum;
use super::album_tile::OpenArtist;
use super::cover_cache::CoverCache;
use super::library::LibraryContent;
use super::player_bar::PlayerBar;
use super::{AppShell, Screen};
use crate::music_library::MusicLibrary;

pub(super) const SEARCH_DEBOUNCE: Duration = Duration::from_millis(250);
const PLACEHOLDER: &str = "Search songs, albums, and artists";

const ARTIST_RESULTS: u16 = 12;
const ALBUM_RESULTS: u16 = 24;
const TRACK_RESULTS: u16 = 50;

enum Results {
    Idle,
    Searching,
    Ready {
        query: SearchQuery,
        items: LibraryItems,
    },
    Failed,
}

pub(super) struct PaletteServices {
    pub(super) library: Arc<dyn MusicLibrary>,
    pub(super) covers: Entity<CoverCache>,
    pub(super) player: Option<Entity<PlayerBar>>,
}

pub(super) struct CommandPalette {
    services: PaletteServices,
    input: Entity<InputState>,
    open: bool,
    return_focus: Option<FocusHandle>,
    results: Results,
    pending: Option<Task<()>>,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<OpenAlbum> for CommandPalette {}

impl EventEmitter<OpenArtist> for CommandPalette {}

impl CommandPalette {
    pub(super) fn new(
        services: PaletteServices,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(PLACEHOLDER));
        let subscriptions = [
            cx.subscribe(&input, |palette, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    palette.schedule_search(cx);
                }
            }),
            cx.observe(&services.covers, |_, _, cx| cx.notify()),
        ];
        Self {
            services,
            input,
            open: false,
            return_focus: None,
            results: Results::Idle,
            pending: None,
            _subscriptions: subscriptions,
        }
    }

    pub(super) fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.open {
            self.return_focus = window.focused(cx);
            self.open = true;
        }
        cx.defer_in(window, |palette, window, cx| {
            palette
                .input
                .update(cx, |input, cx| input.focus(window, cx));
        });
        cx.notify();
    }

    pub(super) fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.open {
            return;
        }
        self.open = false;
        if let Some(focus) = self.return_focus.take() {
            window.focus(&focus, cx);
        }
        cx.notify();
    }

    #[cfg(test)]
    pub(super) fn is_open(&self) -> bool {
        self.open
    }

    #[cfg(test)]
    pub(super) fn input_focus(&self, cx: &App) -> FocusHandle {
        use gpui_kit::Focusable;
        self.input.focus_handle(cx)
    }

    fn current_query(&self, cx: &App) -> Option<SearchQuery> {
        SearchQuery::try_from(self.input.read(cx).value().as_ref()).ok()
    }

    fn schedule_search(&mut self, cx: &mut Context<Self>) {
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
        self.pending = Some(cx.spawn(async move |palette, cx| {
            cx.background_executor().timer(SEARCH_DEBOUNCE).await;
            if palette.update(cx, Self::show_searching).is_err() {
                return;
            }
            let requested = query.clone();
            let result = cx
                .background_spawn(async move { library.search(&requested, pages) })
                .await;
            if palette
                .update(cx, |palette, cx| palette.finish_search(&query, result, cx))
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
        query: &SearchQuery,
        result: Result<LibraryItems, SubsonicError>,
        cx: &mut Context<Self>,
    ) {
        if self.current_query(cx).as_ref() != Some(query) {
            tracing::debug!("dropped results for a query the palette no longer shows");
            return;
        }
        match result {
            Ok(items) => {
                self.results = Results::Ready {
                    query: query.clone(),
                    items,
                };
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

    #[cfg(test)]
    pub(super) fn shown_query(&self) -> Option<&SearchQuery> {
        match &self.results {
            Results::Ready { query, .. } => Some(query),
            Results::Idle | Results::Searching | Results::Failed => None,
        }
    }

    fn play_song(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Results::Ready { items, .. } = &self.results else {
            return;
        };
        let tracks = items.tracks.clone();
        self.close(window, cx);
        if let Some(player) = &self.services.player {
            player.update(cx, |player, _| player.play(tracks, index));
        }
    }

    fn open_album(&mut self, id: AlbumId, window: &mut Window, cx: &mut Context<Self>) {
        self.close(window, cx);
        cx.emit(OpenAlbum(id));
    }

    fn open_artist(&mut self, id: ArtistId, window: &mut Window, cx: &mut Context<Self>) {
        self.close(window, cx);
        cx.emit(OpenArtist(id));
    }
}

fn search_pages() -> Result<SearchPages, PageError> {
    Ok(SearchPages {
        artists: Page::new(ARTIST_RESULTS, 0)?,
        albums: Page::new(ALBUM_RESULTS, 0)?,
        tracks: Page::new(TRACK_RESULTS, 0)?,
    })
}

impl AppShell {
    pub(super) fn command_palette(&self) -> Option<Entity<CommandPalette>> {
        match &self.screen {
            Screen::Library {
                content: LibraryContent::Ready(browser),
                ..
            } => Some(browser.palette.clone()),
            Screen::Library { .. } | Screen::Connect(_) => None,
        }
    }

    pub(super) fn open_command_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.collapse_now_playing(cx);
        self.close_action_menu(cx);
        if let Some(palette) = self.command_palette() {
            palette.update(cx, |palette, cx| palette.open(window, cx));
        }
    }
}

#[cfg(test)]
mod tests;
