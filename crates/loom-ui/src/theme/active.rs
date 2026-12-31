use loom_domain::{AccentColor, Theme, WindowMaterial};

use super::accent::with_accent;
use super::color::{Rgba, TRANSPARENT};
use super::contrast::{darken, lighten};
use super::contrast_level::ContrastLevel;
use super::glass::solid;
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

const OUTLINE_HOVER_SHARE: f32 = 0.5;
const OUTLINE_ACTIVE_SHARE: f32 = 0.7;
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
    pub hover_edge: Option<Rgba>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InputColors {
    pub background: Rgba,
    pub border: Rgba,
    pub foreground: Rgba,
    pub placeholder: Rgba,
    pub ring: Rgba,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GlassFinish {
    #[default]
    Frosted,
    Solid,
}

impl GlassFinish {
    pub(super) const fn applied_to(self, color: Rgba) -> Rgba {
        match self {
            Self::Frosted => color,
            Self::Solid => solid(color),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActiveTheme {
    pub appearance: Appearance,
    pub material: WindowMaterial,
    pub accent: AccentColor,
    pub palette: Palette,
    pub finish: GlassFinish,
}

impl ActiveTheme {
    #[must_use]
    pub fn new(
        appearance: Appearance,
        material: WindowMaterial,
        accent: AccentColor,
        contrast: ContrastLevel,
    ) -> Self {
        if let Some(theme) = contrast.theme() {
            return Self {
                appearance: theme.appearance(),
                material: WindowMaterial::Opaque,
                accent,
                palette: theme.palette(),
                finish: GlassFinish::default(),
            };
        }
        let material = if contrast.is_increased() {
            WindowMaterial::Opaque
        } else {
            material
        };
        let palette = with_accent(material_palette(material, appearance), accent);
        Self {
            appearance,
            material,
            accent,
            palette: if contrast.is_increased() {
                palette.with_increased_contrast(appearance)
            } else {
                palette
            },
            finish: GlassFinish::default(),
        }
    }

    #[must_use]
    pub const fn with_finish(self, finish: GlassFinish) -> Self {
        Self { finish, ..self }
    }

    pub(crate) fn page_cover(&self) -> Rgba {
        self.finish.applied_to(self.palette.page_ground())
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
        if let Some(theme) = self.palette.contrast.theme() {
            return theme.button_colors();
        }
        let accent = self.palette.accent;
        if self.palette.contrast.is_increased() {
            let shade = match self.appearance {
                Appearance::Light => darken,
                Appearance::Dark => lighten,
            };
            return ButtonColors {
                base: accent,
                hover: shade(accent, PRESS_SHADE),
                active: shade(accent, 2.0 * PRESS_SHADE),
                label: self.palette.on_accent,
                hover_edge: None,
            };
        }
        ButtonColors {
            base: accent,
            hover: lighten(accent, PRESS_SHADE),
            active: darken(accent, PRESS_SHADE),
            label: self.palette.on_accent,
            hover_edge: None,
        }
    }

    #[must_use]
    pub fn outline_button_colors(&self) -> ButtonColors {
        if let Some(theme) = self.palette.contrast.theme() {
            return theme.outline_button_colors();
        }
        let input = self.input_colors();
        let (hover, active) = if self.palette.contrast.is_increased() {
            (
                self.palette.hover_background,
                self.palette.selected_background,
            )
        } else {
            (
                faded(input.border, OUTLINE_HOVER_SHARE),
                faded(input.border, OUTLINE_ACTIVE_SHARE),
            )
        };
        ButtonColors {
            base: input.background,
            hover,
            active,
            label: input.foreground,
            hover_edge: None,
        }
    }

    #[must_use]
    pub fn disabled_input_colors(&self) -> InputColors {
        if let Some(theme) = self.palette.contrast.theme() {
            return theme.disabled_input_colors();
        }
        let colors = self.input_colors();
        InputColors {
            background: faded(colors.border, DISABLED_INPUT_OPACITY),
            foreground: faded(colors.foreground, DISABLED_TEXT_OPACITY),
            placeholder: faded(colors.placeholder, DISABLED_TEXT_OPACITY),
            ..colors
        }
    }

    pub(crate) const fn focus_ring(&self) -> Rgba {
        let ring = self.input_colors().ring;
        if self.palette.contrast.is_increased() {
            return ring;
        }
        Rgba {
            a: FOCUS_RING_OPACITY,
            ..ring
        }
    }

    #[must_use]
    pub const fn input_colors(&self) -> InputColors {
        if let Some(theme) = self.palette.contrast.theme() {
            return theme.input_colors();
        }
        if self.palette.contrast.is_increased() {
            return InputColors {
                background: self.palette.surface,
                border: self.palette.border,
                foreground: self.palette.text,
                placeholder: self.palette.muted_text,
                ring: self.palette.text,
            };
        }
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

    #[test]
    fn active_theme_constants_keep_their_exact_values() {
        assert!((PRESS_SHADE - 0.1).abs() < f32::EPSILON);
        assert!((PANE - 0.28).abs() < f32::EPSILON);
        assert!((BLURRED_SHELL - 0.85).abs() < f32::EPSILON);
        assert!((GLASS_DARK_SHELL - 0.65).abs() < f32::EPSILON);
        assert!((GLASS_LIGHT_SHELL - 0.8).abs() < f32::EPSILON);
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
            let active = ActiveTheme::new(
                appearance,
                material,
                AccentColor::Theme,
                ContrastLevel::Standard,
            );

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
        let opaque = ActiveTheme::new(
            Appearance::Dark,
            WindowMaterial::Opaque,
            AccentColor::Theme,
            ContrastLevel::Standard,
        );
        let blurred = ActiveTheme::new(
            Appearance::Dark,
            WindowMaterial::Blurred,
            AccentColor::Theme,
            ContrastLevel::Standard,
        );
        let glass = ActiveTheme::new(
            Appearance::Dark,
            WindowMaterial::Glass,
            AccentColor::Theme,
            ContrastLevel::Standard,
        );

        assert_eq!(opaque.kit_background(), DARK.page_background);
        assert_eq!(blurred.kit_background(), TRANSPARENT);
        assert_eq!(glass.kit_background(), TRANSPARENT);
    }

    #[test]
    fn a_disabled_input_dims_like_gpui() {
        let theme = ActiveTheme::new(
            Appearance::Dark,
            WindowMaterial::Opaque,
            AccentColor::Theme,
            ContrastLevel::Standard,
        );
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
            ContrastLevel::Standard,
        );
        let accent = active.palette.accent;
        let colors = active.button_colors();

        assert_eq!(colors.base, accent);
        assert_eq!(colors.label, active.palette.on_accent);
        assert_eq!(colors.hover, lighten(accent, PRESS_SHADE));
        assert_eq!(colors.active, darken(accent, PRESS_SHADE));
    }
}
