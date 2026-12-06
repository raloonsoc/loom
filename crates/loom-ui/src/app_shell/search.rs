use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{
    AnyElement, App, AppContext, Context, Entity, EventEmitter, FontWeight, InteractiveElement,
    IntoElement, ParentElement, Render, SharedString, StatefulInteractiveElement, Styled,
    Subscription, Task, Window, div, px,
};
use loom_domain::{Album, AlbumId, Artist, ArtistId, LibraryItems, SearchQuery};
use loom_subsonic::{Page, PageError, SearchPages, SubsonicError};

use super::album_grid::OpenAlbum;
use super::album_tile::{Tile, TileShape, render_tile};
use super::cover_cache::CoverCache;
use super::player_bar::PlayerBar;
use super::track_table::TrackTable;
use crate::assets::IconName;
use crate::music_library::MusicLibrary;
use crate::theme::palette;

pub(super) const SEARCH_DEBOUNCE: Duration = Duration::from_millis(250);
pub(super) const SEARCH_FIELD_ID: &str = "search-field";
pub(super) const TRACKS_LIST_ID: &str = "search-track";
const ALBUM_TILE_PREFIX: &str = "search-album";
const ARTIST_TILE_PREFIX: &str = "search-artist";
const PAGE_ID: &str = "search-page";
pub(super) const PLACEHOLDER: &str = "Search music";
const TITLE: &str = "Search";
const HINT: &str = "Find artists, albums, and songs on your server.";
const SEARCHING_LABEL: &str = "Searching…";
const FAILED_LABEL: &str = "Couldn't search the server.";
const NO_RESULTS_PREFIX: &str = "No results for";
const ARTISTS_HEADING: &str = "Artists";
const ALBUMS_HEADING: &str = "Albums";
const SONGS_HEADING: &str = "Songs";
const ALBUM_COUNT_SUFFIX: &str = "albums";

const ARTIST_RESULTS: u16 = 12;
const ALBUM_RESULTS: u16 = 24;
const TRACK_RESULTS: u16 = 50;

const PAGE_PADDING: f32 = 40.0;
const PAGE_BOTTOM_PADDING: f32 = 120.0;
const TITLE_SIZE: f32 = 32.0;
const STATUS_SIZE: f32 = 15.0;
const HEADING_SIZE: f32 = 18.0;
const SECTION_GAP: f32 = 32.0;
const HEADING_GAP: f32 = 12.0;
const TILE_WIDTH: f32 = 160.0;
const TILE_GAP: f32 = 20.0;

pub(super) struct OpenArtist(pub(super) ArtistId);

enum SearchState {
    Idle,
    Searching,
    Ready {
        query: SearchQuery,
        artists: Vec<Artist>,
        albums: Vec<Album>,
    },
    Failed,
}

pub(super) struct SearchView {
    library: Arc<dyn MusicLibrary>,
    covers: Entity<CoverCache>,
    pub(super) input: Entity<InputState>,
    pub(super) tracks: Entity<TrackTable>,
    state: SearchState,
    pending: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<OpenAlbum> for SearchView {}

impl EventEmitter<OpenArtist> for SearchView {}

impl SearchView {
    pub(super) fn new(
        library: Arc<dyn MusicLibrary>,
        covers: Entity<CoverCache>,
        player: Option<Entity<PlayerBar>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(PLACEHOLDER));
        let tracks = cx.new(|cx| TrackTable::new(TRACKS_LIST_ID, player, cx));
        let subscriptions = vec![
            cx.subscribe(&input, |view, _, event: &InputEvent, cx| match event {
                InputEvent::Change => view.schedule_search(cx),
                InputEvent::PressEnter { .. } => {
                    view.tracks
                        .update(cx, |tracks, cx| tracks.play_highlighted(cx));
                }
                InputEvent::Focus | InputEvent::Blur => {}
            }),
            cx.observe(&covers, |_, _, cx| cx.notify()),
            cx.observe(&tracks, |_, _, cx| cx.notify()),
        ];

        Self {
            library,
            covers,
            input,
            tracks,
            state: SearchState::Idle,
            pending: None,
            _subscriptions: subscriptions,
        }
    }

    fn current_query(&self, cx: &App) -> Option<SearchQuery> {
        SearchQuery::try_from(self.input.read(cx).value().as_ref()).ok()
    }

    fn schedule_search(&mut self, cx: &mut Context<Self>) {
        let Some(query) = self.current_query(cx) else {
            self.pending = None;
            self.state = SearchState::Idle;
            self.tracks
                .update(cx, |tracks, cx| tracks.set_tracks(Vec::new(), cx));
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
        let library = Arc::clone(&self.library);
        self.pending = Some(cx.spawn(async move |view, cx| {
            cx.background_executor().timer(SEARCH_DEBOUNCE).await;
            if view.update(cx, SearchView::show_searching).is_err() {
                return;
            }
            let requested = query.clone();
            let result = cx
                .background_spawn(async move { library.search(&requested, pages) })
                .await;
            if view
                .update(cx, |view, cx| view.finish_search(&query, result, cx))
                .is_err()
            {
                tracing::debug!("the search view closed before the results arrived");
            }
        }));
    }

    fn show_searching(&mut self, cx: &mut Context<Self>) {
        if matches!(self.state, SearchState::Idle | SearchState::Failed) {
            self.state = SearchState::Searching;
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
            tracing::debug!("dropped results for a query the field no longer shows");
            return;
        }
        let items = match result {
            Ok(items) => items,
            Err(error) => {
                tracing::warn!(%error, "the search failed");
                self.state = SearchState::Failed;
                cx.notify();
                return;
            }
        };
        let LibraryItems {
            artists,
            albums,
            tracks,
        } = items;
        self.tracks
            .update(cx, |table, cx| table.set_tracks(tracks, cx));
        self.state = SearchState::Ready {
            query: query.clone(),
            artists,
            albums,
        };
        cx.notify();
    }

    #[cfg(test)]
    pub(super) fn shown_query(&self) -> Option<&SearchQuery> {
        match &self.state {
            SearchState::Ready { query, .. } => Some(query),
            SearchState::Idle | SearchState::Searching | SearchState::Failed => None,
        }
    }

    pub(super) fn move_highlight(&self, step: isize, cx: &mut Context<Self>) {
        self.tracks
            .update(cx, |tracks, cx| tracks.move_highlight(step, cx));
    }

    fn render_status(message: SharedString, cx: &App) -> AnyElement {
        div()
            .text_size(px(STATUS_SIZE))
            .text_color(palette(cx).muted_text)
            .child(message)
            .into_any_element()
    }

    fn render_section(heading: &'static str, body: impl IntoElement) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(HEADING_GAP))
            .child(
                div()
                    .text_size(px(HEADING_SIZE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(heading),
            )
            .child(body)
            .into_any_element()
    }

    fn render_artists(&self, artists: &[Artist], cx: &mut Context<Self>) -> AnyElement {
        let tiles = artists
            .iter()
            .enumerate()
            .map(|(position, artist)| {
                let cover = artist
                    .cover_art
                    .as_ref()
                    .and_then(|id| self.covers.update(cx, |covers, cx| covers.cover(id, cx)));
                let id = artist.id.clone();
                let view = cx.entity().downgrade();
                render_tile(
                    Tile {
                        id: (ARTIST_TILE_PREFIX, position).into(),
                        name: artist.name.clone().into(),
                        subtitle: artist
                            .album_count
                            .map_or_else(String::new, |count| {
                                format!("{count} {ALBUM_COUNT_SUFFIX}")
                            })
                            .into(),
                        cover,
                        placeholder: IconName::Artist,
                        shape: TileShape::Round,
                    },
                    px(TILE_WIDTH),
                    move |_, _, cx| {
                        if let Some(view) = view.upgrade() {
                            view.update(cx, |_, cx| cx.emit(OpenArtist(id.clone())));
                        }
                    },
                    cx,
                )
            })
            .collect::<Vec<_>>();
        Self::render_section(
            ARTISTS_HEADING,
            div().flex().flex_wrap().gap(px(TILE_GAP)).children(tiles),
        )
    }

    fn render_albums(&self, albums: &[Album], cx: &mut Context<Self>) -> AnyElement {
        let tiles = albums
            .iter()
            .enumerate()
            .map(|(position, album)| {
                let cover = album
                    .cover_art
                    .as_ref()
                    .and_then(|id| self.covers.update(cx, |covers, cx| covers.cover(id, cx)));
                let id: AlbumId = album.id.clone();
                let view = cx.entity().downgrade();
                render_tile(
                    Tile {
                        id: (ALBUM_TILE_PREFIX, position).into(),
                        name: album.name.clone().into(),
                        subtitle: album.artist.clone().unwrap_or_default().into(),
                        cover,
                        placeholder: IconName::Album,
                        shape: TileShape::Square,
                    },
                    px(TILE_WIDTH),
                    move |_, _, cx| {
                        if let Some(view) = view.upgrade() {
                            view.update(cx, |_, cx| cx.emit(OpenAlbum(id.clone())));
                        }
                    },
                    cx,
                )
            })
            .collect::<Vec<_>>();
        Self::render_section(
            ALBUMS_HEADING,
            div().flex().flex_wrap().gap(px(TILE_GAP)).children(tiles),
        )
    }

    fn render_results(&self, cx: &mut Context<Self>) -> AnyElement {
        let (query, artists, albums) = match &self.state {
            SearchState::Idle => return Self::render_status(HINT.into(), cx),
            SearchState::Searching => return Self::render_status(SEARCHING_LABEL.into(), cx),
            SearchState::Failed => return Self::render_status(FAILED_LABEL.into(), cx),
            SearchState::Ready {
                query,
                artists,
                albums,
            } => (query, artists, albums),
        };
        let has_tracks = !self.tracks.read(cx).tracks().is_empty();
        if artists.is_empty() && albums.is_empty() && !has_tracks {
            return Self::render_status(format!("{NO_RESULTS_PREFIX} “{query}”.").into(), cx);
        }
        let mut sections = Vec::new();
        if !artists.is_empty() {
            sections.push(self.render_artists(artists, cx));
        }
        if !albums.is_empty() {
            sections.push(self.render_albums(albums, cx));
        }
        if has_tracks {
            sections.push(Self::render_section(SONGS_HEADING, self.tracks.clone()));
        }
        div()
            .flex()
            .flex_col()
            .gap(px(SECTION_GAP))
            .children(sections)
            .into_any_element()
    }
}

impl Render for SearchView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id(PAGE_ID)
            .size_full()
            .overflow_y_scroll()
            .p(px(PAGE_PADDING))
            .pb(px(PAGE_BOTTOM_PADDING))
            .flex()
            .flex_col()
            .gap(px(SECTION_GAP))
            .bg(palette(cx).surface)
            .child(
                div()
                    .text_size(px(TITLE_SIZE))
                    .font_weight(FontWeight::BOLD)
                    .child(TITLE),
            )
            .child(self.render_results(cx))
    }
}

fn search_pages() -> Result<SearchPages, PageError> {
    Ok(SearchPages {
        artists: Page::new(ARTIST_RESULTS, 0)?,
        albums: Page::new(ALBUM_RESULTS, 0)?,
        tracks: Page::new(TRACK_RESULTS, 0)?,
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui_kit as gpui;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AnyWindowHandle, TestAppContext};
    use loom_audio::Command;
    use loom_domain::{AlbumId, PlaybackQueue};

    use super::*;
    use crate::app_shell::artist_page::{ALBUM_TILE_PREFIX as ARTIST_ALBUM_PREFIX, ArtistPage};
    use crate::app_shell::library::LibraryContent;
    use crate::app_shell::sidebar::LibraryView;
    use crate::app_shell::test_support::{
        FakeConnector, FakeLibrary, click, open_shell, saved_server,
    };
    use crate::app_shell::track_table::row_id;
    use crate::app_shell::{AppShell, Page, Screen};
    use crate::keymap::FOCUS_SEARCH_KEYS;

    const TYPED: [&str; 4] = ["j", "o", "n", "i"];
    const FINAL_QUERY: &str = "joni";
    const STALE_QUERY: &str = "jon";

    struct Opened {
        window: AnyWindowHandle,
        shell: Entity<AppShell>,
        connector: Arc<FakeConnector>,
    }

    impl Opened {
        fn search(&self, cx: &TestAppContext) -> Option<Entity<SearchView>> {
            cx.read(|cx| match &self.shell.read(cx).screen {
                Screen::Library {
                    content: LibraryContent::Ready(browser),
                    ..
                } => Some(browser.search.clone()),
                Screen::Library { .. } | Screen::Connect(_) => None,
            })
        }

        fn page(&self, cx: &TestAppContext) -> Option<Page> {
            cx.read(|cx| match &self.shell.read(cx).screen {
                Screen::Library { page, .. } => Some(*page),
                Screen::Connect(_) => None,
            })
        }

        fn artist_page(&self, cx: &TestAppContext) -> Option<Entity<ArtistPage>> {
            cx.read(|cx| match &self.shell.read(cx).screen {
                Screen::Library {
                    content: LibraryContent::Ready(browser),
                    ..
                } => browser.artist.as_ref().map(|(page, _)| page.clone()),
                Screen::Library { .. } | Screen::Connect(_) => None,
            })
        }

        fn shown_query(&self, cx: &TestAppContext) -> Option<String> {
            let search = self.search(cx)?;
            cx.read(|cx| search.read(cx).shown_query().map(ToString::to_string))
        }

        fn press(&self, cx: &mut TestAppContext, keys: &str) -> Option<()> {
            cx.update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                window.press(keys, cx);
            })
            .ok()?;
            cx.run_until_parked();
            Some(())
        }
    }

    fn open_library(cx: &mut TestAppContext) -> Option<Opened> {
        let connector = Arc::new(FakeConnector::default());
        let server = saved_server().ok()?;
        let (window, shell) = open_shell(cx, Arc::clone(&connector), Some(server)).ok()?;
        cx.run_until_parked();
        Some(Opened {
            window,
            shell,
            connector,
        })
    }

    fn type_query(opened: &Opened, cx: &mut TestAppContext) -> Option<()> {
        click(cx, opened.window, SEARCH_FIELD_ID)?;
        for letter in TYPED {
            cx.update_window(opened.window, |_, window, cx| window.input(letter, cx))
                .ok()?;
            cx.run_until_parked();
        }
        cx.executor().advance_clock(SEARCH_DEBOUNCE);
        cx.run_until_parked();
        Some(())
    }

    fn searched(opened: &Opened, cx: &mut TestAppContext) -> bool {
        type_query(opened, cx).is_some()
    }

    #[gpui::test]
    fn typing_quickly_searches_only_for_the_final_query(cx: &mut TestAppContext) {
        let opened = open_library(cx);
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };

        assert!(searched(&opened, cx));

        assert_eq!(
            opened
                .connector
                .library
                .search_requests()
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            vec![FINAL_QUERY.to_owned()]
        );
        assert_eq!(opened.shown_query(cx), Some(FINAL_QUERY.to_owned()));
        assert_eq!(opened.page(cx), Some(Page::Library(LibraryView::Search)));
    }

    #[gpui::test]
    fn late_results_for_an_older_query_are_dropped(cx: &mut TestAppContext) {
        let opened = open_library(cx);
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };
        assert!(searched(&opened, cx));
        let Some(search) = opened.search(cx) else {
            return;
        };
        let stale = SearchQuery::try_from(STALE_QUERY);
        assert!(stale.is_ok(), "the stale query is valid");
        let Ok(stale) = stale else { return };

        cx.update(|cx| {
            search.update(cx, |search, cx| {
                search.finish_search(&stale, Ok(LibraryItems::default()), cx);
            });
        });

        assert_eq!(opened.shown_query(cx), Some(FINAL_QUERY.to_owned()));
        let tracks = cx.read(|cx| search.read(cx).tracks.read(cx).tracks().len());
        assert!(tracks > 0, "the joni results stay on screen");
    }

    #[gpui::test]
    fn pressing_enter_on_a_highlighted_track_plays_it(cx: &mut TestAppContext) {
        let opened = open_library(cx);
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };
        assert!(searched(&opened, cx));

        for keys in ["down", "down", "enter"] {
            assert!(opened.press(cx, keys).is_some());
        }

        let expected = AlbumId::try_from("album-0")
            .ok()
            .and_then(|album| FakeLibrary::tracks(&album).ok())
            .and_then(|tracks| PlaybackQueue::new(tracks, 1).ok());
        assert!(expected.is_some(), "the expected queue is valid");
        assert_eq!(
            opened.connector.player.commands(),
            expected.map(Command::Play).into_iter().collect::<Vec<_>>()
        );
    }

    #[gpui::test]
    fn clicking_a_track_result_plays_it(cx: &mut TestAppContext) {
        let opened = open_library(cx);
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };
        assert!(searched(&opened, cx));

        assert!(click(cx, opened.window, row_id(TRACKS_LIST_ID, 2)).is_some());

        assert!(matches!(
            opened.connector.player.commands().as_slice(),
            [Command::Play(_)]
        ));
    }

    #[gpui::test]
    fn the_search_shortcut_opens_the_search_page(cx: &mut TestAppContext) {
        let opened = open_library(cx);
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };

        assert!(opened.press(cx, FOCUS_SEARCH_KEYS).is_some());

        assert_eq!(opened.page(cx), Some(Page::Library(LibraryView::Search)));
    }

    #[gpui::test]
    fn an_artist_result_opens_its_page_and_its_albums(cx: &mut TestAppContext) {
        let opened = open_library(cx);
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };
        assert!(searched(&opened, cx));

        assert!(click(cx, opened.window, (ARTIST_TILE_PREFIX, 0_usize)).is_some());
        let albums = opened
            .artist_page(cx)
            .map(|page| cx.read(|cx| page.read(cx).album_count()));
        assert_eq!(albums, Some(1));

        assert!(click(cx, opened.window, (ARTIST_ALBUM_PREFIX, 0_usize)).is_some());
        let album_open = cx.read(|cx| match &opened.shell.read(cx).screen {
            Screen::Library {
                content: LibraryContent::Ready(browser),
                ..
            } => browser.album.is_some(),
            Screen::Library { .. } | Screen::Connect(_) => false,
        });
        assert!(album_open, "the artist's album opens");
    }

    #[gpui::test]
    fn an_album_result_opens_the_album(cx: &mut TestAppContext) {
        let opened = open_library(cx);
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };
        assert!(searched(&opened, cx));

        assert!(click(cx, opened.window, (ALBUM_TILE_PREFIX, 0_usize)).is_some());

        let album_open = cx.read(|cx| match &opened.shell.read(cx).screen {
            Screen::Library {
                content: LibraryContent::Ready(browser),
                ..
            } => browser.album.is_some(),
            Screen::Library { .. } | Screen::Connect(_) => false,
        });
        assert!(album_open, "the album opens from the search results");
    }
}
