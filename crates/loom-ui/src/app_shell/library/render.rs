use super::{LibraryContent, PAGE_LAYER_ID};
use crate::app_shell::immersive::Immersion;
use crate::app_shell::player_bar::{PlayerBar, Sheet};
use crate::app_shell::sidebar::LibraryView;
use crate::app_shell::{AppShell, Page};
use crate::theme::palette;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, App, Context, Div, ElementId, Entity, FontWeight, IntoElement, SharedString, div,
    px,
};
use gpui_kit::{InteractiveElement, ParentElement, Styled, TestSupportExt};
use loom_domain::Server;

const BODY_SIZE: f32 = 14.0;
const CONNECTING_LABEL: &str = "Connecting to";
const CONNECTING_PAGE: &str = "page-connecting";
const EMPTY_PAGE: &str = "page-empty";
const FAILED_PAGE: &str = "page-failed";
const PAGE_PADDING: f32 = 40.0;
const PLAYER_BAR_INSET: f32 = 16.0;
const SECTION_GAP: f32 = 8.0;
const TITLE_SIZE: f32 = 32.0;

impl AppShell {
    pub(in crate::app_shell) fn render_library(
        &self,
        server: &Server,
        page: Page,
        content: &LibraryContent,
        immersion: Immersion,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let shown = (!immersion.covers_page()).then(|| {
            let (key, main) = match page {
                Page::Library(view) => Self::render_library_view(server, view, content, cx),
                Page::Settings(section) => (
                    ElementId::Name(section.entry_id().into()),
                    self.render_settings(section, server, content, cx),
                ),
            };
            Self::render_page_transition(key, main, cx)
        });
        let main = div()
            .id(PAGE_LAYER_ID)
            .test_support()
            .size_full()
            .opacity(1.0 - immersion.level())
            .children(shown);

        let (player_bar, sheet) = match content {
            LibraryContent::Ready(browser) => (browser.player_bar.clone(), browser.sheet(cx)),
            LibraryContent::Connecting | LibraryContent::Failed(_) => (None, Sheet::Closed),
        };

        div()
            .size_full()
            .flex()
            .child(Self::render_sidebar(page, content, immersion, cx))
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

    pub(super) fn place_player(player_bar: Entity<PlayerBar>, sheet: Sheet) -> Div {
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

    pub(super) fn render_library_view(
        server: &Server,
        view: LibraryView,
        content: &LibraryContent,
        cx: &Context<Self>,
    ) -> (ElementId, AnyElement) {
        match content {
            LibraryContent::Ready(browser) => browser.shown_view(view).map_or_else(
                || (ElementId::Name(EMPTY_PAGE.into()), div().into_any_element()),
                |shown| (ElementId::View(shown.entity_id()), shown.into_any_element()),
            ),
            LibraryContent::Connecting => (
                ElementId::Name(CONNECTING_PAGE.into()),
                Self::render_placeholder(
                    view,
                    format!("{CONNECTING_LABEL} {}…", server.url.as_str()).into(),
                    false,
                    cx,
                ),
            ),
            LibraryContent::Failed(error) => (
                ElementId::Name(FAILED_PAGE.into()),
                Self::render_placeholder(view, error.to_string().into(), true, cx),
            ),
        }
    }

    pub(super) fn render_placeholder(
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
