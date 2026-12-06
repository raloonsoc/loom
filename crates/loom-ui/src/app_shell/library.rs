use std::sync::Arc;

use gpui_kit::component::input::InputEvent;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, App, AppContext, Context, Div, Entity, FontWeight, IntoElement, ParentElement,
    SharedString, Styled, Subscription, Window, div, px,
};
use loom_domain::{AlbumId, ArtistId, MediaControlRequest, Server, Settings};

use super::album_detail::AlbumPage;
use super::album_grid::{AlbumGrid, OpenAlbum};
use super::artist_page::ArtistPage;
use super::cover_cache::CoverCache;
use super::media_bridge::MediaBridge;
use super::player_bar::{
    MediaChanged, ModesChanged, PlayerBar, PlayerPreferences, Sheet, SheetChanged,
};
use super::search::{OpenArtist, SearchView};
use super::sidebar::LibraryView;
use super::{AppShell, Page, Screen};
use crate::music_library::MusicLibrary;
use crate::playback::Playback;
use crate::server_connector::{ConnectError, ServerConnector, Session};
use crate::theme::palette;

const CONNECTING_LABEL: &str = "Connecting to";

const PAGE_PADDING: f32 = 40.0;
const SECTION_GAP: f32 = 8.0;
const TITLE_SIZE: f32 = 32.0;
const BODY_SIZE: f32 = 14.0;
const PLAYER_BAR_INSET: f32 = 16.0;

pub(super) struct Browser {
    library: Arc<dyn MusicLibrary>,
    covers: Entity<CoverCache>,
    pub(super) player_bar: Option<Entity<PlayerBar>>,
    pub(super) grid: Entity<AlbumGrid>,
    pub(super) album: Option<(Entity<AlbumPage>, Subscription)>,
    pub(super) artist: Option<(Entity<ArtistPage>, [Subscription; 2])>,
    pub(super) search: Entity<SearchView>,
    _album_opened: Subscription,
    _search_events: [Subscription; 3],
    _modes_changed: Option<Subscription>,
    _sheet_changed: Option<Subscription>,
    _media_requests: Option<Subscription>,
    _media_changed: Option<Subscription>,
}

impl Browser {
    fn detail(&self) -> Option<AnyElement> {
        if let Some((page, _)) = &self.album {
            return Some(page.clone().into_any_element());
        }
        self.artist
            .as_ref()
            .map(|(page, _)| page.clone().into_any_element())
    }

    pub(super) fn sheet(&self, cx: &App) -> Sheet {
        self.player_bar
            .as_ref()
            .map_or(Sheet::Closed, |bar| bar.read(cx).sheet)
    }
}

pub(super) enum LibraryContent {
    Connecting,
    Ready(Box<Browser>),
    Failed(ConnectError),
}

impl LibraryContent {
    pub(super) fn ready(
        server: &Server,
        library: Arc<dyn MusicLibrary>,
        playback: Option<Playback>,
        settings: Settings,
        media: &Entity<MediaBridge>,
        window: &mut Window,
        cx: &mut Context<AppShell>,
    ) -> Self {
        media.update(cx, |bridge, _| {
            bridge.connect(server.id.clone(), Arc::clone(&library));
        });
        let covers = cx.new(|_| CoverCache::new(Arc::clone(&library)));
        let preferences = PlayerPreferences::from(settings);
        let player_bar = playback.map(|playback| {
            let covers = covers.clone();
            let library = Arc::clone(&library);
            cx.new(|cx| PlayerBar::new(playback, covers, library, preferences, window, cx))
        });
        let modes_changed = player_bar.as_ref().map(|bar| {
            cx.subscribe(bar, |shell, _, modes: &ModesChanged, cx| {
                shell.remember_modes(*modes, cx);
            })
        });
        let sheet_changed = player_bar
            .as_ref()
            .map(|bar| cx.subscribe(bar, |_, _, _: &SheetChanged, cx| cx.notify()));
        let media_requests = player_bar.clone().map(|bar| {
            cx.subscribe_in(
                media,
                window,
                move |_, _, request: &MediaControlRequest, window, cx| {
                    bar.update(cx, |bar, cx| bar.handle_media_request(*request, window, cx));
                },
            )
        });
        let media_changed = player_bar.as_ref().map(|bar| {
            let media = media.clone();
            cx.subscribe(bar, move |_, _, MediaChanged(update): &MediaChanged, cx| {
                media.update(cx, |bridge, cx| bridge.show(update.clone(), cx));
            })
        });
        let grid = cx
            .new(|cx| AlbumGrid::new(Arc::clone(&library), covers.clone(), player_bar.clone(), cx));
        let album_opened = cx.subscribe_in(&grid, window, |shell, _, OpenAlbum(id), window, cx| {
            shell.open_album(id.clone(), window, cx);
        });
        let search = cx.new(|cx| {
            SearchView::new(
                Arc::clone(&library),
                covers.clone(),
                player_bar.clone(),
                window,
                cx,
            )
        });
        let search_input = search.read(cx).input.clone();
        let search_events = [
            cx.subscribe_in(&search, window, |shell, _, OpenAlbum(id), window, cx| {
                shell.open_album(id.clone(), window, cx);
            }),
            cx.subscribe_in(&search, window, |shell, _, OpenArtist(id), window, cx| {
                shell.open_artist(id.clone(), window, cx);
            }),
            cx.subscribe(&search_input, |shell, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change | InputEvent::Focus) {
                    shell.show_view(LibraryView::Search, cx);
                }
            }),
        ];

        Self::Ready(Box::new(Browser {
            library,
            covers,
            player_bar,
            grid,
            album: None,
            artist: None,
            search,
            _album_opened: album_opened,
            _search_events: search_events,
            _modes_changed: modes_changed,
            _sheet_changed: sheet_changed,
            _media_requests: media_requests,
            _media_changed: media_changed,
        }))
    }
}

impl AppShell {
    pub(super) fn resume(
        connector: Arc<dyn ServerConnector>,
        server: Server,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        cx.spawn_in(window, async move |shell, cx| {
            let result = cx
                .background_spawn(async move { connector.resume(server) })
                .await;
            if shell
                .update_in(cx, |shell, window, cx| {
                    shell.finish_resume(result, window, cx);
                })
                .is_err()
            {
                tracing::debug!("the app shell closed before the server reconnected");
            }
        })
        .detach();
    }

    fn open_album(&mut self, id: AlbumId, window: &mut Window, cx: &mut Context<Self>) {
        let Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } = &mut self.screen
        else {
            return;
        };
        let (library, covers, player) = (
            Arc::clone(&browser.library),
            browser.covers.clone(),
            browser.player_bar.clone(),
        );
        let page = cx.new(|cx| AlbumPage::new(id, library, covers, player, window, cx));
        let observed = cx.observe(&page, |_, _, cx| cx.notify());
        let Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } = &mut self.screen
        else {
            return;
        };
        browser.album = Some((page, observed));
        cx.notify();
    }

    fn open_artist(&mut self, id: ArtistId, window: &Window, cx: &mut Context<Self>) {
        let Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } = &mut self.screen
        else {
            return;
        };
        let (library, covers) = (Arc::clone(&browser.library), browser.covers.clone());
        let page = cx.new(|cx| ArtistPage::new(id, library, covers, cx));
        let subscriptions = [
            cx.observe(&page, |_, _, cx| cx.notify()),
            cx.subscribe_in(&page, window, |shell, _, OpenAlbum(id), window, cx| {
                shell.open_album(id.clone(), window, cx);
            }),
        ];
        let Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } = &mut self.screen
        else {
            return;
        };
        browser.album = None;
        browser.artist = Some((page, subscriptions));
        cx.notify();
    }

    pub(super) fn collapse_now_playing(&self, cx: &mut Context<Self>) {
        let Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } = &self.screen
        else {
            return;
        };
        if let Some(bar) = &browser.player_bar {
            bar.update(cx, PlayerBar::collapse);
        }
    }

    pub(super) fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } = &self.screen
        else {
            return;
        };
        let input = browser.search.read(cx).input.clone();
        self.show_view(LibraryView::Search, cx);
        input.update(cx, |input, cx| input.focus(window, cx));
    }

    pub(super) fn move_search_highlight(&self, step: isize, cx: &mut Context<Self>) {
        let Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } = &self.screen
        else {
            return;
        };
        browser
            .search
            .update(cx, |search, cx| search.move_highlight(step, cx));
    }

    pub(super) fn close_detail(&mut self, cx: &mut Context<Self>) {
        let Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } = &mut self.screen
        else {
            return;
        };
        if browser.album.take().is_none() {
            browser.artist = None;
        }
        cx.notify();
    }

    pub(super) fn close_details(&mut self, cx: &mut Context<Self>) {
        let Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } = &mut self.screen
        else {
            return;
        };
        browser.album = None;
        browser.artist = None;
        cx.notify();
    }

    fn finish_resume(
        &mut self,
        result: Result<Session, ConnectError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let content = match result {
            Ok(session) => LibraryContent::ready(
                &session.server,
                session.library,
                session.playback,
                self.settings,
                &self.media.clone(),
                window,
                cx,
            ),
            Err(error) => LibraryContent::Failed(error),
        };
        if let Screen::Library {
            content: current, ..
        } = &mut self.screen
        {
            *current = content;
        }
        cx.notify();
    }

    pub(super) fn render_library(
        &self,
        server: &Server,
        page: Page,
        content: &LibraryContent,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let main = match page {
            Page::Library(view) => Self::render_library_view(server, view, content, cx),
            Page::Settings(section) => self.render_settings(section, server, content, cx),
        };

        let (player_bar, sheet) = match content {
            LibraryContent::Ready(browser) => (browser.player_bar.clone(), browser.sheet(cx)),
            LibraryContent::Connecting | LibraryContent::Failed(_) => (None, Sheet::Closed),
        };

        div()
            .size_full()
            .flex()
            .child(Self::render_sidebar(page, content, cx))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .h_full()
                    .overflow_hidden()
                    .border_t_1()
                    .border_color(palette(cx).border)
                    .child(main)
                    .when_some(player_bar, |main, player_bar| {
                        main.child(Self::place_player(player_bar, sheet))
                    }),
            )
    }

    fn place_player(player_bar: Entity<PlayerBar>, sheet: Sheet) -> Div {
        match sheet {
            Sheet::Closed => div()
                .absolute()
                .bottom(px(PLAYER_BAR_INSET))
                .left(px(PLAYER_BAR_INSET))
                .right(px(PLAYER_BAR_INSET))
                .child(player_bar),
            Sheet::Open | Sheet::Closing => div().absolute().inset_0().child(player_bar),
        }
    }

    fn render_library_view(
        server: &Server,
        view: LibraryView,
        content: &LibraryContent,
        cx: &Context<Self>,
    ) -> AnyElement {
        if let LibraryContent::Ready(browser) = content
            && let Some(detail) = browser.detail()
        {
            return detail;
        }
        match (view, content) {
            (LibraryView::Albums, LibraryContent::Ready(browser)) => {
                browser.grid.clone().into_any_element()
            }
            (LibraryView::Search, LibraryContent::Ready(browser)) => {
                browser.search.clone().into_any_element()
            }
            (LibraryView::Albums | LibraryView::Search, LibraryContent::Connecting) => {
                Self::render_placeholder(
                    view,
                    format!("{CONNECTING_LABEL} {}…", server.url.as_str()).into(),
                    false,
                    cx,
                )
            }
            (_, LibraryContent::Failed(error)) => {
                Self::render_placeholder(view, error.to_string().into(), true, cx)
            }
            (LibraryView::Artists, LibraryContent::Connecting | LibraryContent::Ready(_)) => {
                Self::render_placeholder(view, server.url.as_str().to_owned().into(), false, cx)
            }
        }
    }

    fn render_placeholder(
        view: LibraryView,
        message: SharedString,
        failed: bool,
        cx: &App,
    ) -> AnyElement {
        div()
            .size_full()
            .p(px(PAGE_PADDING))
            .flex()
            .flex_col()
            .gap(px(SECTION_GAP))
            .bg(palette(cx).surface)
            .child(
                div()
                    .text_size(px(TITLE_SIZE))
                    .font_weight(FontWeight::BOLD)
                    .child(view.label()),
            )
            .child(
                div()
                    .text_size(px(BODY_SIZE))
                    .text_color(if failed {
                        palette(cx).danger_text
                    } else {
                        palette(cx).muted_text
                    })
                    .child(message),
            )
            .into_any_element()
    }
}
