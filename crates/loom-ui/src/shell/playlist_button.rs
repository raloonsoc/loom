use rune::{Cursor, El, Spring, Tx, icon, row, text};

use super::Shell;
use crate::ButtonColors;
use crate::theme::{FOCUS_RING_WIDTH, TRANSPARENT, gpui_scaled_text_style, hex};
use crate::visual::button_press;
use crate::visual::hoverable_button;
use crate::{ActiveTheme, IconName, Rgba};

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
const LIGHT_GHOST_FOREGROUND: Rgba = hex(0x1717_17ff);
const DARK_GHOST_FOREGROUND: Rgba = hex(0xfafa_faff);
const LIGHT_GHOST_HOVER: Rgba = hex(0xf5f5_f5ff);
const DARK_GHOST_HOVER: Rgba = hex(0x2626_2680);
const LIGHT_GHOST_ACTIVE: Rgba = hex(0xe5e5_e5b3);
const DARK_GHOST_ACTIVE: Rgba = hex(0x2f2f_2fb3);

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
    button: ButtonColors,
    border: Option<Rgba>,
}

fn colors(variant: Variant, theme: &ActiveTheme) -> Colors {
    match variant {
        Variant::Primary => Colors {
            button: theme.button_colors(),
            border: None,
        },
        Variant::Outline => Colors {
            button: theme.outline_button_colors(),
            border: Some(theme.input_colors().border),
        },
        Variant::Danger if theme.palette.contrast.is_increased() => Colors {
            button: ButtonColors {
                base: theme.palette.surface,
                hover: theme.palette.danger_surface,
                active: theme.palette.danger_surface,
                label: theme.palette.danger_text,
                hover_edge: theme.outline_button_colors().hover_edge,
            },
            border: Some(theme.palette.danger_border),
        },
        Variant::Danger => {
            let danger = theme.palette.danger;
            Colors {
                button: ButtonColors {
                    base: see_through(danger, DANGER_REST),
                    hover: see_through(danger, DANGER_HOVER),
                    active: see_through(danger, DANGER_ACTIVE),
                    label: danger,
                    hover_edge: None,
                },
                border: None,
            }
        }
        Variant::Ghost if theme.palette.contrast.theme().is_some() => Colors {
            button: theme.outline_button_colors(),
            border: None,
        },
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
                button: ButtonColors {
                    base: TRANSPARENT,
                    hover,
                    active,
                    label: foreground,
                    hover_edge: None,
                },
                border: None,
            }
        }
    }
}

const fn see_through(color: Rgba, alpha: f32) -> Rgba {
    Rgba { a: alpha, ..color }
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
    let mut element = hoverable_button(row(), &colors.button)
        .key(look.key)
        .h(height)
        .items_center()
        .justify_center()
        .radius(RADIUS)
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
        element = element.border_layout().border(BORDER, border.into());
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
        element =
            element.child(icon(icon_name.icon(), icon_size).color(colors.button.label.into()));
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
                .color(colors.button.label.into()),
        );
    }
    element
}

#[cfg(test)]
mod tests {
    use loom_domain::{AccentColor, WindowMaterial};

    use super::{Variant, colors};
    use crate::{ActiveTheme, Appearance, ContrastLevel, Rgba, contrast, mix};

    const READABLE: f32 = 7.0;

    fn painted(fill: Rgba, surface: Rgba) -> Rgba {
        mix(surface, Rgba { a: 1.0, ..fill }, fill.a)
    }

    #[test]
    fn every_button_label_stays_readable_with_increased_contrast() {
        for appearance in [Appearance::Light, Appearance::Dark] {
            let theme = ActiveTheme::new(
                appearance,
                WindowMaterial::Opaque,
                AccentColor::Theme,
                ContrastLevel::Increased,
            );
            for variant in [
                Variant::Primary,
                Variant::Outline,
                Variant::Danger,
                Variant::Ghost,
            ] {
                let colors = colors(variant, &theme);
                for fill in [
                    colors.button.base,
                    colors.button.hover,
                    colors.button.active,
                ] {
                    let reached =
                        contrast(colors.button.label, painted(fill, theme.palette.surface));
                    assert!(
                        reached >= READABLE,
                        "{variant:?} in {appearance:?} only reaches {reached}"
                    );
                }
            }
        }
    }
}
