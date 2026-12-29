use rune::{Cursor, Cx, El, Tx, icon, row, text};

use super::hover_ease::hover_surface;
use super::press::button_press;
use super::selection::outline_hovered;
use crate::theme::gpui_text_style;
use crate::{IconName, Palette};

const BUTTON_HEIGHT: f32 = 32.0;
const BUTTON_PADDING_X: f32 = 10.0;
const BUTTON_GAP: f32 = 6.0;
const BUTTON_RADIUS: f32 = 8.0;
const BUTTON_TEXT_SIZE: f32 = 13.0;
const BUTTON_ICON_SIZE: f32 = 14.0;
const BUTTON_TEXT_WEIGHT: f32 = 400.0;

#[must_use]
pub fn header_button<S: 'static>(
    key: impl Into<String>,
    glyph: IconName,
    label: &'static str,
    palette: &Palette,
    cx: &Cx<S>,
    on_click: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    let button = outline_hovered(row(), palette)
        .key(key.into())
        .h(BUTTON_HEIGHT)
        .shrink_by(0.0)
        .px(BUTTON_PADDING_X)
        .items_center()
        .gap(BUTTON_GAP)
        .radius(BUTTON_RADIUS)
        .cursor(Cursor::Pointer)
        .on_press(on_click)
        .child(icon(glyph.icon(), BUTTON_ICON_SIZE).color(palette.muted_text.into()))
        .child(
            text(label)
                .font(gpui_text_style(
                    BUTTON_TEXT_SIZE,
                    BUTTON_TEXT_WEIGHT,
                    cx.env().scale,
                ))
                .color(palette.text.into()),
        );
    hover_surface(button_press(button), palette.hover_background, cx)
}
