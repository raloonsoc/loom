use std::sync::Arc;

use gpui_kit::{
    AnyElement, AppContext, Context, Entity, FontWeight, IntoElement, ParentElement, SharedString,
    Styled, Window, div, px,
};
use loom_domain::Server;

use super::album_grid::AlbumGrid;
use super::sidebar::LibraryView;
use super::{AppShell, Screen};
use crate::music_library::MusicLibrary;
use crate::server_connector::{ConnectError, ServerConnector, Session};
use crate::theme::palette;

const CONNECTING_LABEL: &str = "Connecting to";

const PAGE_PADDING: f32 = 40.0;
const SECTION_GAP: f32 = 8.0;
const TITLE_SIZE: f32 = 32.0;
const BODY_SIZE: f32 = 14.0;

pub(super) enum LibraryContent {
    Connecting,
    Ready(Entity<AlbumGrid>),
    Failed(ConnectError),
}

impl LibraryContent {
    pub(super) fn ready(library: Arc<dyn MusicLibrary>, cx: &mut Context<AppShell>) -> Self {
        Self::Ready(cx.new(|cx| AlbumGrid::new(library, cx)))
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

    fn finish_resume(&mut self, result: Result<Session, ConnectError>, cx: &mut Context<Self>) {
        let content = match result {
            Ok(session) => LibraryContent::ready(session.library, cx),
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
            (LibraryView::Albums, LibraryContent::Ready(grid)) => grid.clone().into_any_element(),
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
            .child(div().flex_1().h_full().child(main))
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
