use loom_domain::{AccentColor, Theme, WindowMaterial};

use super::accent::with_accent;
use super::color::{Rgba, TRANSPARENT};
use super::contrast::{darken, lighten};
use super::palette::{DARK, LIGHT, Palette, hex};

const PRESS_SHADE: f32 = 0.1;

pub(crate) const FOCUS_RING_WIDTH: f32 = 3.0;
const FOCUS_RING_OPACITY: f32 = 0.5;
const LIGHT_INPUT_BACKGROUND: Rgba = hex(0xffff_ffff);
const LIGHT_INPUT_BORDER: Rgba = hex(0xe5e5_e5ff);
const LIGHT_INPUT_FOREGROUND: Rgba = hex(0x0a0a_0aff);
const LIGHT_INPUT_PLACEHOLDER: Rgba = hex(0x7373_73ff);
const LIGHT_INPUT_RING: Rgba = hex(0xa3a3_a3ff);

const DARK_INPUT_BACKGROUND: Rgba = Rgba {
    r: 47.0 / 255.0,
    g: 47.0 / 255.0,
    b: 47.0 / 255.0,
    a: 0.3,
};
const DARK_INPUT_BORDER: Rgba = hex(0x2f2f_2fff);
const DARK_INPUT_FOREGROUND: Rgba = hex(0xfafa_faff);
const DARK_INPUT_PLACEHOLDER: Rgba = hex(0xa3a3_a3ff);
const DARK_INPUT_RING: Rgba = hex(0x7373_73ff);

const DISABLED_INPUT_OPACITY: f32 = 0.4;
const DISABLED_TEXT_OPACITY: f32 = 0.5;

const PANE: f32 = 0.28;
const BLURRED_SHELL: f32 = 0.85;
const GLASS_DARK_SHELL: f32 = 0.65;
const GLASS_LIGHT_SHELL: f32 = 0.8;

const LIGHT_BLURRED: Palette = LIGHT.translucent(BLURRED_SHELL, PANE);
const DARK_BLURRED: Palette = DARK.translucent(BLURRED_SHELL, PANE);
const LIGHT_GLASS: Palette = LIGHT.translucent(GLASS_LIGHT_SHELL, PANE);
const DARK_GLASS: Palette = DARK.translucent(GLASS_DARK_SHELL, PANE);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Appearance {
    Light,
    Dark,
}

impl Appearance {
    #[must_use]
    pub const fn resolve(theme: Theme, system_dark: bool) -> Self {
        match (theme, system_dark) {
            (Theme::Light, _) | (Theme::System, false) => Self::Light,
            (Theme::Dark, _) | (Theme::System, true) => Self::Dark,
        }
    }

    #[must_use]
    pub const fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ButtonColors {
    pub base: Rgba,
    pub hover: Rgba,
    pub active: Rgba,
    pub label: Rgba,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InputColors {
    pub background: Rgba,
    pub border: Rgba,
    pub foreground: Rgba,
    pub placeholder: Rgba,
    pub ring: Rgba,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActiveTheme {
    pub appearance: Appearance,
    pub material: WindowMaterial,
    pub accent: AccentColor,
    pub palette: Palette,
}

impl ActiveTheme {
    #[must_use]
    pub fn new(appearance: Appearance, material: WindowMaterial, accent: AccentColor) -> Self {
        Self {
            appearance,
            material,
            accent,
            palette: with_accent(material_palette(material, appearance), accent),
        }
    }

    #[must_use]
    pub fn kit_background(&self) -> Rgba {
        if self.material.is_translucent() {
            TRANSPARENT
        } else {
            self.palette.page_background
        }
    }

    #[must_use]
    pub fn button_colors(&self) -> ButtonColors {
        let accent = self.palette.accent;
        ButtonColors {
            base: accent,
            hover: lighten(accent, PRESS_SHADE),
            active: darken(accent, PRESS_SHADE),
            label: self.palette.on_accent,
        }
    }

    #[must_use]
    pub fn disabled_input_colors(&self) -> InputColors {
        let colors = self.input_colors();
        InputColors {
            background: faded(colors.border, DISABLED_INPUT_OPACITY),
            foreground: faded(colors.foreground, DISABLED_TEXT_OPACITY),
            placeholder: faded(colors.placeholder, DISABLED_TEXT_OPACITY),
            ..colors
        }
    }

    pub(crate) const fn focus_ring(&self) -> Rgba {
        Rgba {
            a: FOCUS_RING_OPACITY,
            ..self.input_colors().ring
        }
    }

    #[must_use]
    pub const fn input_colors(&self) -> InputColors {
        match self.appearance {
            Appearance::Light => InputColors {
                background: LIGHT_INPUT_BACKGROUND,
                border: LIGHT_INPUT_BORDER,
                foreground: LIGHT_INPUT_FOREGROUND,
                placeholder: LIGHT_INPUT_PLACEHOLDER,
                ring: LIGHT_INPUT_RING,
            },
            Appearance::Dark => InputColors {
                background: DARK_INPUT_BACKGROUND,
                border: DARK_INPUT_BORDER,
                foreground: DARK_INPUT_FOREGROUND,
                placeholder: DARK_INPUT_PLACEHOLDER,
                ring: DARK_INPUT_RING,
            },
        }
    }
}

fn faded(color: Rgba, opacity: f32) -> Rgba {
    Rgba {
        a: color.a * opacity,
        ..color
    }
}

const fn material_palette(material: WindowMaterial, appearance: Appearance) -> &'static Palette {
    match (material, appearance) {
        (WindowMaterial::Opaque, Appearance::Light) => &LIGHT,
        (WindowMaterial::Opaque, Appearance::Dark) => &DARK,
        (WindowMaterial::Blurred, Appearance::Light) => &LIGHT_BLURRED,
        (WindowMaterial::Blurred, Appearance::Dark) => &DARK_BLURRED,
        (WindowMaterial::Glass, Appearance::Light) => &LIGHT_GLASS,
        (WindowMaterial::Glass, Appearance::Dark) => &DARK_GLASS,
    }
}

#[cfg(test)]
mod tests {
    use loom_domain::Hue;

    use super::*;
    use crate::theme::gpui_const_value;

    const GPUI_SOURCE: &str = include_str!("../../../loom-ui/src/theme/active.rs");

    fn gpui_float(declaration: &str) -> Result<f32, Box<dyn std::error::Error>> {
        let value = gpui_const_value(GPUI_SOURCE, declaration)
            .ok_or_else(|| format!("{declaration} is missing from active.rs"))?;
        Ok(value.parse()?)
    }

    #[test]
    fn active_constants_match_gpui() -> Result<(), Box<dyn std::error::Error>> {
        for (declaration, ours) in [
            ("const PRESS_SHADE: f32 = ", PRESS_SHADE),
            ("const PANE: f32 = ", PANE),
            ("const BLURRED_SHELL: f32 = ", BLURRED_SHELL),
            ("const GLASS_DARK_SHELL: f32 = ", GLASS_DARK_SHELL),
            ("const GLASS_LIGHT_SHELL: f32 = ", GLASS_LIGHT_SHELL),
        ] {
            let theirs = gpui_float(declaration)?;
            assert!(
                (ours - theirs).abs() < f32::EPSILON,
                "{declaration} differs"
            );
        }
        Ok(())
    }

    #[test]
    fn the_system_theme_follows_the_window_appearance() {
        assert_eq!(Appearance::resolve(Theme::System, true), Appearance::Dark);
        assert_eq!(Appearance::resolve(Theme::System, false), Appearance::Light);
    }

    #[test]
    fn an_explicit_theme_ignores_the_window_appearance() {
        assert_eq!(Appearance::resolve(Theme::Light, true), Appearance::Light);
        assert_eq!(Appearance::resolve(Theme::Dark, false), Appearance::Dark);
    }

    #[test]
    fn is_dark_reflects_the_resolved_appearance() {
        assert!(!Appearance::Light.is_dark());
        assert!(Appearance::Dark.is_dark());
    }

    #[test]
    fn each_material_uses_its_own_palette() {
        let cases = [
            (WindowMaterial::Opaque, Appearance::Light, LIGHT),
            (WindowMaterial::Opaque, Appearance::Dark, DARK),
            (WindowMaterial::Blurred, Appearance::Light, LIGHT_BLURRED),
            (WindowMaterial::Blurred, Appearance::Dark, DARK_BLURRED),
            (WindowMaterial::Glass, Appearance::Light, LIGHT_GLASS),
            (WindowMaterial::Glass, Appearance::Dark, DARK_GLASS),
        ];

        for (material, appearance, palette) in cases {
            let active = ActiveTheme::new(appearance, material, AccentColor::Theme);

            assert_eq!(active.appearance, appearance);
            assert_eq!(active.material, material);
            assert_eq!(active.accent, AccentColor::Theme);
            assert_eq!(active.palette, palette);
        }
    }

    #[test]
    fn the_translucent_palettes_thin_the_shell_and_pane() {
        let cases = [
            (LIGHT_BLURRED, BLURRED_SHELL),
            (DARK_BLURRED, BLURRED_SHELL),
            (LIGHT_GLASS, GLASS_LIGHT_SHELL),
            (DARK_GLASS, GLASS_DARK_SHELL),
        ];

        for (palette, shell) in cases {
            assert!((palette.page_background.a - shell).abs() < f32::EPSILON);
            assert!((palette.sidebar_background.a - PANE).abs() < f32::EPSILON);
            assert!((palette.surface.a - PANE).abs() < f32::EPSILON);
        }
    }

    #[test]
    fn translucent_materials_let_the_window_show_through() {
        let opaque = ActiveTheme::new(Appearance::Dark, WindowMaterial::Opaque, AccentColor::Theme);
        let blurred = ActiveTheme::new(
            Appearance::Dark,
            WindowMaterial::Blurred,
            AccentColor::Theme,
        );
        let glass = ActiveTheme::new(Appearance::Dark, WindowMaterial::Glass, AccentColor::Theme);

        assert_eq!(opaque.kit_background(), DARK.page_background);
        assert_eq!(blurred.kit_background(), TRANSPARENT);
        assert_eq!(glass.kit_background(), TRANSPARENT);
    }

    #[test]
    fn a_disabled_input_dims_like_gpui() {
        let theme = ActiveTheme::new(Appearance::Dark, WindowMaterial::Opaque, AccentColor::Theme);
        let colors = theme.disabled_input_colors();

        assert_eq!(colors.background, faded(DARK_INPUT_BORDER, 0.4));
        assert_eq!(colors.foreground, faded(DARK_INPUT_FOREGROUND, 0.5));
        assert_eq!(colors.border, DARK_INPUT_BORDER);
    }

    #[test]
    fn button_colors_follow_the_accent_and_shade_on_press() {
        let active = ActiveTheme::new(
            Appearance::Dark,
            WindowMaterial::Opaque,
            AccentColor::Swatch(Hue::Blue),
        );
        let accent = active.palette.accent;
        let colors = active.button_colors();

        assert_eq!(colors.base, accent);
        assert_eq!(colors.label, active.palette.on_accent);
        assert_eq!(colors.hover, lighten(accent, PRESS_SHADE));
        assert_eq!(colors.active, darken(accent, PRESS_SHADE));
    }
}
