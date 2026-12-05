use gpui_kit::{Context, FontWeight, IntoElement, ParentElement, SharedString, Styled, div, px};
use loom_domain::Server;

use super::AppShell;
use super::sidebar::LibraryView;
use crate::theme::palette;

const CONNECTED_LABEL: &str = "Connected";

const PAGE_PADDING: f32 = 40.0;
const SECTION_GAP: f32 = 8.0;
const TITLE_SIZE: f32 = 32.0;
const BODY_SIZE: f32 = 14.0;
const PILL_SIZE: f32 = 12.0;
const PILL_PADDING_X: f32 = 8.0;
const PILL_PADDING_Y: f32 = 2.0;
const PILL_RADIUS: f32 = 6.0;
const PILL_DOT_SIZE: f32 = 6.0;

impl AppShell {
    pub(super) fn render_library(
        server: &Server,
        view: LibraryView,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .child(Self::render_sidebar(view, cx))
            .child(
                div()
                    .flex_1()
                    .h_full()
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
                            .flex()
                            .items_center()
                            .gap(px(SECTION_GAP))
                            .text_size(px(BODY_SIZE))
                            .text_color(palette::muted_text())
                            .child(Self::render_connected_pill())
                            .child(SharedString::from(server.url.as_str().to_owned())),
                    ),
            )
    }

    fn render_connected_pill() -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap(px(PILL_PADDING_X / 2.0))
            .px(px(PILL_PADDING_X))
            .py(px(PILL_PADDING_Y))
            .rounded(px(PILL_RADIUS))
            .bg(palette::success_surface())
            .text_color(palette::success_text())
            .text_size(px(PILL_SIZE))
            .font_weight(FontWeight::MEDIUM)
            .child(
                div()
                    .size(px(PILL_DOT_SIZE))
                    .rounded_full()
                    .bg(palette::success()),
            )
            .child(CONNECTED_LABEL)
    }
}
