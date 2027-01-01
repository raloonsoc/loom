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
const SMALL_HEIGHT: f32 = 36.0;
const SMALL_PADDING_LEFT: f32 = 13.0;
const SMALL_PADDING_RIGHT: f32 = 16.0;
const SMALL_MENU_PADDING_RIGHT: f32 = 11.0;
const SMALL_GAP: f32 = 7.0;
const SMALL_ICON_SIZE: f32 = 15.0;
const ROUND_ICON_SIZE: f32 = 18.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PillKind {
    Primary,
    Quiet,
    Danger,
}

impl PillKind {
    fn colors(self, theme: &ActiveTheme) -> ButtonColors {
        match self {
            Self::Primary => theme.button_colors(),
            Self::Quiet => theme.quiet_button_colors(),
            Self::Danger => theme.danger_button_colors(),
        }
    }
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
    let colors = kind.colors(theme);
    pill(key, label, kind, &colors, theme)
        .pl(PILL_PADDING_LEFT)
        .pr(PILL_PADDING_RIGHT)
        .gap(PILL_GAP)
        .child(icon(glyph.icon(), PILL_ICON_SIZE).color(colors.label.into()))
        .child(pill_label(label, &colors, scale))
}

#[must_use]
pub(crate) fn menu_pill(
    key: &'static str,
    glyph: IconName,
    label: &'static str,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    let ink = theme.quiet_button_colors().label;
    pill_button(key, glyph, label, PillKind::Quiet, theme, scale)
        .pr(PILL_PADDING_LEFT)
        .child(icon(IconName::Collapse.icon(), PILL_ICON_SIZE).color(ink.into()))
}

#[must_use]
pub(crate) fn text_pill(
    key: &'static str,
    label: &'static str,
    kind: PillKind,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    let colors = kind.colors(theme);
    pill(key, label, kind, &colors, theme)
        .px(PILL_PADDING_RIGHT)
        .child(pill_label(label, &colors, scale))
}

fn pill(
    key: &'static str,
    label: &'static str,
    kind: PillKind,
    colors: &ButtonColors,
    theme: &ActiveTheme,
) -> El {
    let button = control(key, PILL_HEIGHT, label, colors, theme);
    match kind {
        PillKind::Primary => button,
        PillKind::Quiet => edged(button, theme),
        PillKind::Danger => button
            .border_layout()
            .border(theme.quiet_edge_width(), theme.palette.danger_border.into()),
    }
}

fn pill_label(label: &'static str, colors: &ButtonColors, scale: f32) -> El {
    text(label)
        .truncate()
        .font(gpui_text_style(PILL_TEXT_SIZE, PILL_TEXT_WEIGHT, scale))
        .color(colors.label.into())
}

#[must_use]
pub(crate) fn small_pill(
    key: &'static str,
    glyph: IconName,
    label: &'static str,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    let colors = theme.quiet_button_colors();
    edged(control(key, SMALL_HEIGHT, label, &colors, theme), theme)
        .pl(SMALL_PADDING_LEFT)
        .pr(SMALL_PADDING_RIGHT)
        .gap(SMALL_GAP)
        .child(icon(glyph.icon(), SMALL_ICON_SIZE).color(colors.label.into()))
        .child(pill_label(label, &colors, scale))
}

#[must_use]
pub(crate) fn small_menu_pill(
    key: &'static str,
    glyph: IconName,
    label: &'static str,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    let ink = theme.quiet_button_colors().label;
    small_pill(key, glyph, label, theme, scale)
        .pr(SMALL_MENU_PADDING_RIGHT)
        .child(icon(IconName::Collapse.icon(), SMALL_ICON_SIZE).color(ink.into()))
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
    round_button_with(key, side, (glyph, ROUND_ICON_SIZE), ink, label, theme)
}

#[must_use]
pub(crate) fn round_button_with(
    key: &'static str,
    side: f32,
    (glyph, glyph_size): (IconName, f32),
    ink: Rgba,
    label: &str,
    theme: &ActiveTheme,
) -> El {
    edged(
        control(key, side, label, &theme.quiet_button_colors(), theme).w(side),
        theme,
    )
    .help(label)
    .child(icon(glyph.icon(), glyph_size).color(ink.into()))
}
