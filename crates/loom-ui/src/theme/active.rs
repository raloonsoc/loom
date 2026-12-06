use gpui_kit::{App, Global, WindowAppearance};
use loom_domain::Theme;

use super::palette::{DARK, LIGHT, Palette};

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

    const fn palette(self) -> &'static Palette {
        match self {
            Self::Light => &LIGHT,
            Self::Dark => &DARK,
        }
    }
}

struct ActiveTheme(Appearance);

impl Global for ActiveTheme {}

pub(crate) fn apply_theme(theme: Theme, system: WindowAppearance, cx: &mut App) {
    let appearance = Appearance::resolve(theme, system);
    if active_appearance(cx) == appearance && cx.has_global::<ActiveTheme>() {
        return;
    }
    cx.set_global(ActiveTheme(appearance));
    cx.refresh_windows();
}

pub(crate) fn active_appearance(cx: &App) -> Appearance {
    cx.try_global::<ActiveTheme>()
        .map_or(Appearance::Light, |ActiveTheme(appearance)| *appearance)
}

pub(crate) fn palette(cx: &App) -> &'static Palette {
    active_appearance(cx).palette()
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
