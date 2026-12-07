use gpui_kit::{
    App, ClickEvent, InteractiveElement, IntoElement, ParentElement, Rgba,
    StatefulInteractiveElement, Styled, TestSupportExt, Window, div, px, svg,
};

use super::hover_ease::HoverEase;
use crate::assets::IconName;
use crate::theme::palette;

const BUTTON_HEIGHT: f32 = 32.0;
const BUTTON_PADDING_X: f32 = 10.0;
const BUTTON_GAP: f32 = 6.0;
const BUTTON_RADIUS: f32 = 8.0;
const BUTTON_TEXT_SIZE: f32 = 13.0;
const BUTTON_ICON_SIZE: f32 = 14.0;

pub(super) fn render_header_button<F>(
    id: &'static str,
    icon: IconName,
    label: &'static str,
    on_click: F,
    cx: &App,
) -> impl IntoElement + use<F>
where
    F: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
{
    let hover = palette(cx).hover_background;
    let button = div()
        .id(id)
        .test_support()
        .h(px(BUTTON_HEIGHT))
        .px(px(BUTTON_PADDING_X))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(BUTTON_GAP))
        .rounded(px(BUTTON_RADIUS))
        .cursor_pointer()
        .text_size(px(BUTTON_TEXT_SIZE))
        .on_click(on_click)
        .child(
            svg()
                .path(icon.path())
                .size(px(BUTTON_ICON_SIZE))
                .text_color(palette(cx).muted_text),
        )
        .child(label);
    HoverEase::new(id, button, move |button, shown| {
        button.bg(Rgba {
            a: hover.a * shown,
            ..hover
        })
    })
}
