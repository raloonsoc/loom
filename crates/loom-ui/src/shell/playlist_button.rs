use rune::{Color, Cursor, El, Spring, Tx, icon, row, text};

use super::Shell;
use crate::theme::{FOCUS_RING_WIDTH, gpui_scaled_text_style};
use crate::visual::button_press;
use crate::{ActiveTheme, IconName};

const HEIGHT_MEDIUM: f32 = 32.0;
const HEIGHT_SMALL: f32 = 20.0;
const PADDING_MEDIUM: f32 = 10.0;
const PADDING_SMALL: f32 = 4.0;
const GAP_MEDIUM: f32 = 8.0;
const GAP_SMALL: f32 = 4.0;
const RADIUS: f32 = 6.0;
const BORDER: f32 = 1.0;
const ICON_MEDIUM: f32 = 16.0;
const ICON_SMALL: f32 = 12.0;
const LABEL_SIZE_MEDIUM: f32 = 14.0;
const LABEL_SIZE_SMALL: f32 = 12.0;
const LABEL_WEIGHT: f32 = 400.0;
const LINE_HEIGHT_FACTOR: f32 = 1.25;
const DANGER_REST: f32 = 0.2;
const DANGER_HOVER: f32 = 0.3;
const DANGER_ACTIVE: f32 = 0.4;
const OUTLINE_HOVER: f32 = 0.5;
const OUTLINE_ACTIVE: f32 = 0.7;
const LIGHT_GHOST_FOREGROUND: u32 = 0x1717_17ff;
const DARK_GHOST_FOREGROUND: u32 = 0xfafa_faff;
const LIGHT_GHOST_HOVER: u32 = 0xf5f5_f5ff;
const DARK_GHOST_HOVER: u32 = 0x2626_2680;
const LIGHT_GHOST_ACTIVE: u32 = 0xe5e5_e5b3;
const DARK_GHOST_ACTIVE: u32 = 0x2f2f_2fb3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Variant {
    Primary,
    Outline,
    Danger,
    Ghost,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Look<'a> {
    pub(super) key: &'a str,
    pub(super) label: Option<&'a str>,
    pub(super) icon: Option<IconName>,
    pub(super) variant: Variant,
    pub(super) small: bool,
}

struct Colors {
    base: Color,
    hover: Color,
    active: Color,
    foreground: Color,
    border: Option<Color>,
}

fn colors(variant: Variant, theme: &ActiveTheme) -> Colors {
    match variant {
        Variant::Primary => {
            let colors = theme.button_colors();
            Colors {
                base: colors.base.into(),
                hover: colors.hover.into(),
                active: colors.active.into(),
                foreground: colors.label.into(),
                border: None,
            }
        }
        Variant::Outline => {
            let colors = theme.input_colors();
            let border: Color = colors.border.into();
            Colors {
                base: colors.background.into(),
                hover: border.alpha(OUTLINE_HOVER),
                active: border.alpha(OUTLINE_ACTIVE),
                foreground: colors.foreground.into(),
                border: Some(border),
            }
        }
        Variant::Danger => {
            let danger: Color = theme.palette.danger.into();
            Colors {
                base: danger.alpha(DANGER_REST),
                hover: danger.alpha(DANGER_HOVER),
                active: danger.alpha(DANGER_ACTIVE),
                foreground: danger,
                border: None,
            }
        }
        Variant::Ghost => {
            let dark = theme.appearance.is_dark();
            let (foreground, hover, active) = if dark {
                (DARK_GHOST_FOREGROUND, DARK_GHOST_HOVER, DARK_GHOST_ACTIVE)
            } else {
                (
                    LIGHT_GHOST_FOREGROUND,
                    LIGHT_GHOST_HOVER,
                    LIGHT_GHOST_ACTIVE,
                )
            };
            Colors {
                base: Color::TRANSPARENT,
                hover: Color::srgba(hover),
                active: Color::srgba(active),
                foreground: Color::srgba(foreground),
                border: None,
            }
        }
    }
}

pub(super) fn button(
    look: Look<'_>,
    theme: &ActiveTheme,
    scale: f32,
    on_press: impl Fn(&mut Shell, &mut Tx) + 'static,
) -> El {
    let colors = colors(look.variant, theme);
    let (height, padding, gap, icon_size, label_size) = if look.small {
        (
            HEIGHT_SMALL,
            PADDING_SMALL,
            GAP_SMALL,
            ICON_SMALL,
            LABEL_SIZE_SMALL,
        )
    } else {
        (
            HEIGHT_MEDIUM,
            PADDING_MEDIUM,
            GAP_MEDIUM,
            ICON_MEDIUM,
            LABEL_SIZE_MEDIUM,
        )
    };
    let icon_only = look.icon.is_some() && look.label.is_none();
    let mut element = row()
        .key(look.key)
        .h(height)
        .items_center()
        .justify_center()
        .radius(RADIUS)
        .fill(colors.base)
        .hover_fill(colors.hover)
        .press_fill(colors.active)
        .cursor(Cursor::Default)
        .motion(Spring::NONE)
        .focusable(true)
        .keyboard_focus_only()
        .preserve_focus_on_press(true)
        .tab_always(true)
        .press_on_return()
        .focus_ring(FOCUS_RING_WIDTH, 0.0, theme.focus_ring().into())
        .role("button")
        .on_press(on_press);
    element = button_press(element);
    if let Some(border) = colors.border {
        element = element.border_layout().border(BORDER, border);
    }
    if let Some(label) = look.label {
        element = element.label(label);
    }
    if icon_only {
        element = element.size(height, height);
    } else {
        element = element.px(padding).gap(gap);
    }
    if let Some(icon_name) = look.icon {
        element = element.child(icon(icon_name.icon(), icon_size).color(colors.foreground));
    }
    if let Some(label) = look.label {
        element = element.child(
            text(label)
                .truncate()
                .font(gpui_scaled_text_style(
                    label_size,
                    LABEL_WEIGHT,
                    LINE_HEIGHT_FACTOR,
                    scale,
                ))
                .color(colors.foreground),
        );
    }
    element
}
