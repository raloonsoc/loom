use std::sync::Arc;

use gpui_kit::{
    AnyElement, AppContext, Context, Entity, FontWeight, IntoElement, ParentElement, SharedString,
    Styled, Subscription, Window, div, px,
};
use loom_domain::{AlbumId, Server};

use super::album_detail::AlbumPage;
use super::album_grid::{AlbumGrid, OpenAlbum};
use super::cover_cache::CoverCache;
use super::sidebar::LibraryView;
use super::{AppShell, Screen};
use crate::music_library::MusicLibrary;
use crate::playback::PlaybackControl;
use crate::server_connector::{ConnectError, ServerConnector, Session};
use crate::theme::palette;

const CONNECTING_LABEL: &str = "Connecting to";

const PAGE_PADDING: f32 = 40.0;
const SECTION_GAP: f32 = 8.0;
const TITLE_SIZE: f32 = 32.0;
const BODY_SIZE: f32 = 14.0;

pub(super) struct Browser {
    library: Arc<dyn MusicLibrary>,
    player: Option<Arc<dyn PlaybackControl>>,
    covers: Entity<CoverCache>,
    pub(super) grid: Entity<AlbumGrid>,
    pub(super) album: Option<(Entity<AlbumPage>, Subscription)>,
    _album_opened: Subscription,
}

pub(super) enum LibraryContent {
    Connecting,
    Ready(Browser),
    Failed(ConnectError),
}

impl LibraryContent {
    pub(super) fn ready(
        library: Arc<dyn MusicLibrary>,
        player: Option<Arc<dyn PlaybackControl>>,
        cx: &mut Context<AppShell>,
    ) -> Self {
        let covers = cx.new(|_| CoverCache::new(Arc::clone(&library)));
        let grid = cx.new(|cx| AlbumGrid::new(Arc::clone(&library), covers.clone(), cx));
        let album_opened = cx.subscribe(&grid, |shell, _, OpenAlbum(id), cx| {
            shell.open_album(id.clone(), cx);
        });

        Self::Ready(Browser {
            library,
            player,
            covers,
            grid,
            album: None,
            _album_opened: album_opened,
        })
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
                .update(cx, |shell, cx| shell.finish_resume(result, cx))
                .is_err()
            {
                tracing::debug!("the app shell closed before the server reconnected");
            }
        })
        .detach();
    }

    fn open_album(&mut self, id: AlbumId, cx: &mut Context<Self>) {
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
            browser.player.clone(),
        );
        let page = cx.new(|cx| AlbumPage::new(id, library, covers, player, cx));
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

    pub(super) fn close_album(&mut self, cx: &mut Context<Self>) {
        let Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } = &mut self.screen
        else {
            return;
        };
        browser.album = None;
        cx.notify();
    }

    fn finish_resume(&mut self, result: Result<Session, ConnectError>, cx: &mut Context<Self>) {
        let content = match result {
            Ok(session) => LibraryContent::ready(session.library, session.player, cx),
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
        server: &Server,
        view: LibraryView,
        content: &LibraryContent,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let main: AnyElement = match (view, content) {
            (LibraryView::Albums, LibraryContent::Ready(browser)) => match &browser.album {
                Some((page, _)) => page.clone().into_any_element(),
                None => browser.grid.clone().into_any_element(),
            },
            (LibraryView::Albums, LibraryContent::Connecting) => Self::render_placeholder(
                view,
                format!("{CONNECTING_LABEL} {}…", server.url.as_str()).into(),
                false,
            ),
            (LibraryView::Albums | LibraryView::Artists, LibraryContent::Failed(error)) => {
                Self::render_placeholder(view, error.to_string().into(), true)
            }
            (LibraryView::Artists, LibraryContent::Connecting | LibraryContent::Ready(_)) => {
                Self::render_placeholder(view, server.url.as_str().to_owned().into(), false)
            }
        };

        div()
            .size_full()
            .flex()
            .child(Self::render_sidebar(view, cx))
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .border_t_1()
                    .border_color(palette::border())
                    .child(main),
            )
    }

    fn render_placeholder(view: LibraryView, message: SharedString, failed: bool) -> AnyElement {
        div()
            .size_full()
            .p(px(PAGE_PADDING))
            .flex()
            .flex_col()
            .gap(px(SECTION_GAP))
            .bg(palette::surface())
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
                        palette::danger_text()
                    } else {
                        palette::muted_text()
                    })
                    .child(message),
            )
            .into_any_element()
    }
}
