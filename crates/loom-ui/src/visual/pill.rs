use rune::{Cursor, El, Spring, icon, row, text};

use super::press::button_press;
use super::selection::hoverable_button;
use crate::theme::{FOCUS_RING_WIDTH, gpui_text_style};
use crate::{ActiveTheme, ButtonColors, IconName, Rgba};

const PILL_HEIGHT: f32 = 40.0;
const PILL_PADDING_LEFT: f32 = 16.0;
const PILL_PADDING_RIGHT: f32 = 20.0;
const PILL_GAP: f32 = 8.0;
const PILL_ICON_SIZE: f32 = 17.0;
const PILL_TEXT_SIZE: f32 = 14.0;
const PILL_TEXT_WEIGHT: f32 = 600.0;
const ROUND_ICON_SIZE: f32 = 18.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PillKind {
    Primary,
    Quiet,
}

fn control(
    key: &'static str,
    height: f32,
    label: &str,
    colors: &ButtonColors,
    theme: &ActiveTheme,
) -> El {
    button_press(
        hoverable_button(row(), colors)
            .key(key)
            .h(height)
            .shrink_by(0.0)
            .center()
            .radius(height / 2.0)
            .cursor(Cursor::Default)
            .motion(Spring::NONE)
            .focusable(true)
            .keyboard_focus_only()
            .preserve_focus_on_press(true)
            .tab_always(true)
            .press_on_return()
            .focus_ring(FOCUS_RING_WIDTH, 0.0, theme.focus_ring().into())
            .role("button")
            .label(label),
    )
}

fn edged(button: El, theme: &ActiveTheme) -> El {
    button
        .border_layout()
        .border(theme.quiet_edge_width(), theme.quiet_edge().into())
}

#[must_use]
pub(crate) fn pill_button(
    key: &'static str,
    glyph: IconName,
    label: &'static str,
    kind: PillKind,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    let colors = match kind {
        PillKind::Primary => theme.button_colors(),
        PillKind::Quiet => theme.quiet_button_colors(),
    };
    let button = control(key, PILL_HEIGHT, label, &colors, theme)
        .pl(PILL_PADDING_LEFT)
        .pr(PILL_PADDING_RIGHT)
        .gap(PILL_GAP);
    match kind {
        PillKind::Primary => button,
        PillKind::Quiet => edged(button, theme),
    }
    .child(icon(glyph.icon(), PILL_ICON_SIZE).color(colors.label.into()))
    .child(
        text(label)
            .truncate()
            .font(gpui_text_style(PILL_TEXT_SIZE, PILL_TEXT_WEIGHT, scale))
            .color(colors.label.into()),
    )
}

#[must_use]
pub(crate) fn round_button(
    key: &'static str,
    side: f32,
    glyph: IconName,
    ink: Rgba,
    label: &str,
    theme: &ActiveTheme,
) -> El {
    edged(
        control(key, side, label, &theme.quiet_button_colors(), theme).w(side),
        theme,
    )
    .help(label)
    .child(icon(glyph.icon(), ROUND_ICON_SIZE).color(ink.into()))
}
