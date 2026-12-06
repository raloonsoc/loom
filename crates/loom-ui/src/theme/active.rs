use gpui_kit::component::{Theme as KitTheme, ThemeMode};
use gpui_kit::{App, Global, Hsla, WindowAppearance, transparent_black};
use loom_domain::{AccentColor, Theme, WindowMaterial};

use super::accent::with_accent;
use super::contrast::{darken, lighten};
use super::palette::{DARK, LIGHT, Palette};

const PRESS_SHADE: f32 = 0.1;

const PANE: f32 = 0.28;
const BLURRED_SHELL: f32 = 0.85;
const MICA_DARK_SHELL: f32 = 0.0;
const MICA_LIGHT_SHELL: f32 = 0.8;
const GLASS_DARK_SHELL: f32 = 0.65;
const GLASS_LIGHT_SHELL: f32 = 0.8;

const LIGHT_BLURRED: Palette = LIGHT.translucent(BLURRED_SHELL, PANE);
const DARK_BLURRED: Palette = DARK.translucent(BLURRED_SHELL, PANE);
const LIGHT_MICA: Palette = LIGHT.translucent(MICA_LIGHT_SHELL, PANE);
const DARK_MICA: Palette = DARK.translucent(MICA_DARK_SHELL, PANE);
const LIGHT_GLASS: Palette = LIGHT.translucent(GLASS_LIGHT_SHELL, PANE);
const DARK_GLASS: Palette = DARK.translucent(GLASS_DARK_SHELL, PANE);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Appearance {
    Light,
    Dark,
}

impl Appearance {
    pub(crate) const fn resolve(theme: Theme, system: WindowAppearance) -> Self {
        match (theme, system) {
            (Theme::Light, _)
            | (Theme::System, WindowAppearance::Light | WindowAppearance::VibrantLight) => {
                Self::Light
            }
            (Theme::Dark, _)
            | (Theme::System, WindowAppearance::Dark | WindowAppearance::VibrantDark) => Self::Dark,
        }
    }

    pub(crate) const fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }

    const fn kit_mode(self) -> ThemeMode {
        match self {
            Self::Light => ThemeMode::Light,
            Self::Dark => ThemeMode::Dark,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct ActiveTheme {
    appearance: Appearance,
    material: WindowMaterial,
    accent: AccentColor,
    palette: Palette,
}

impl ActiveTheme {
    fn new(appearance: Appearance, material: WindowMaterial, accent: AccentColor) -> Self {
        Self {
            appearance,
            material,
            accent,
            palette: with_accent(material_palette(material, appearance), accent),
        }
    }

    fn kit_background(&self) -> Hsla {
        if self.material.is_translucent() {
            transparent_black()
        } else {
            self.palette.page_background.into()
        }
    }

    fn style_kit(&self, kit: &mut KitTheme) {
        let accent = self.palette.accent;
        let (base, hover, active, label) = (
            Hsla::from(accent),
            Hsla::from(lighten(accent, PRESS_SHADE)),
            Hsla::from(darken(accent, PRESS_SHADE)),
            Hsla::from(self.palette.on_accent),
        );
        kit.tokens.background = self.kit_background().into();
        kit.primary = base;
        kit.primary_hover = hover;
        kit.primary_active = active;
        kit.primary_foreground = label;
        kit.button_primary = base;
        kit.button_primary_hover = hover;
        kit.button_primary_active = active;
        kit.button_primary_foreground = label;
        kit.tokens.primary = base.into();
        kit.tokens.primary_hover = hover.into();
        kit.tokens.primary_active = active.into();
        kit.tokens.button_primary = base.into();
        kit.tokens.button_primary_hover = hover.into();
        kit.tokens.button_primary_active = active.into();
    }
}

impl Global for ActiveTheme {}

const fn material_palette(material: WindowMaterial, appearance: Appearance) -> &'static Palette {
    match (material, appearance) {
        (WindowMaterial::Opaque, Appearance::Light) => &LIGHT,
        (WindowMaterial::Opaque, Appearance::Dark) => &DARK,
        (WindowMaterial::Blurred, Appearance::Light) => &LIGHT_BLURRED,
        (WindowMaterial::Blurred, Appearance::Dark) => &DARK_BLURRED,
        (WindowMaterial::Mica, Appearance::Light) => &LIGHT_MICA,
        (WindowMaterial::Mica, Appearance::Dark) => &DARK_MICA,
        (WindowMaterial::Glass, Appearance::Light) => &LIGHT_GLASS,
        (WindowMaterial::Glass, Appearance::Dark) => &DARK_GLASS,
    }
}

pub(crate) fn apply_theme(
    theme: Theme,
    usable_material: WindowMaterial,
    accent: AccentColor,
    system: WindowAppearance,
    cx: &mut App,
) -> Appearance {
    let active = ActiveTheme::new(Appearance::resolve(theme, system), usable_material, accent);
    if cx.has_global::<KitTheme>() {
        KitTheme::change(active.appearance.kit_mode(), None, cx);
        active.style_kit(KitTheme::global_mut(cx));
    }
    if cx.try_global::<ActiveTheme>() != Some(&active) {
        cx.set_global(active);
        cx.refresh_windows();
    }
    active.appearance
}

#[cfg(test)]
pub(crate) fn active_appearance(cx: &App) -> Appearance {
    cx.try_global::<ActiveTheme>()
        .map_or(Appearance::Light, |active| active.appearance)
}

pub(crate) fn palette(cx: &App) -> &Palette {
    cx.try_global::<ActiveTheme>()
        .map_or(&LIGHT, |active| &active.palette)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_system_theme_follows_the_window_appearance() {
        assert_eq!(
            Appearance::resolve(Theme::System, WindowAppearance::VibrantDark),
            Appearance::Dark
        );
        assert_eq!(
            Appearance::resolve(Theme::System, WindowAppearance::Light),
            Appearance::Light
        );
    }

    #[test]
    fn an_explicit_theme_ignores_the_window_appearance() {
        assert_eq!(
            Appearance::resolve(Theme::Light, WindowAppearance::Dark),
            Appearance::Light
        );
        assert_eq!(
            Appearance::resolve(Theme::Dark, WindowAppearance::Light),
            Appearance::Dark
        );
    }
}
