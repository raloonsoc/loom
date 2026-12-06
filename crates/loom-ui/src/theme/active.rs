use gpui_kit::component::Theme as KitTheme;
use gpui_kit::{App, Global, Hsla, WindowAppearance, transparent_black};
use loom_domain::{Theme, WindowMaterial};

use super::palette::{DARK, LIGHT, Palette};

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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ActiveTheme {
    appearance: Appearance,
    material: WindowMaterial,
}

impl ActiveTheme {
    const DEFAULT: Self = Self {
        appearance: Appearance::Light,
        material: WindowMaterial::Opaque,
    };

    const fn palette(self) -> &'static Palette {
        match (self.material, self.appearance) {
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

    fn kit_background(self) -> Hsla {
        if self.material.is_translucent() {
            transparent_black()
        } else {
            self.palette().page_background.into()
        }
    }
}

impl Global for ActiveTheme {}

pub(crate) fn apply_theme(
    theme: Theme,
    usable_material: WindowMaterial,
    system: WindowAppearance,
    cx: &mut App,
) -> Appearance {
    let active = ActiveTheme {
        appearance: Appearance::resolve(theme, system),
        material: usable_material,
    };
    if cx.has_global::<KitTheme>() {
        KitTheme::global_mut(cx).tokens.background = active.kit_background().into();
    }
    if cx.try_global::<ActiveTheme>() != Some(&active) {
        cx.set_global(active);
        cx.refresh_windows();
    }
    active.appearance
}

fn active(cx: &App) -> ActiveTheme {
    cx.try_global::<ActiveTheme>()
        .copied()
        .unwrap_or(ActiveTheme::DEFAULT)
}

#[cfg(test)]
pub(crate) fn active_appearance(cx: &App) -> Appearance {
    active(cx).appearance
}

pub(crate) fn palette(cx: &App) -> &'static Palette {
    active(cx).palette()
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
