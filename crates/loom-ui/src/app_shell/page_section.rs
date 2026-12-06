use gpui_kit::{
    AnyElement, App, FontWeight, IntoElement, ParentElement, SharedString, Styled, div, px,
};

use crate::theme::palette;

const STATUS_SIZE: f32 = 15.0;
const HEADING_SIZE: f32 = 18.0;
const HEADING_GAP: f32 = 12.0;

pub(super) fn render_status(message: impl Into<SharedString>, cx: &App) -> AnyElement {
    div()
        .text_size(px(STATUS_SIZE))
        .text_color(palette(cx).muted_text)
        .child(message.into())
        .into_any_element()
}

pub(super) fn render_section(heading: &'static str, body: impl IntoElement) -> AnyElement {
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
