use loom_domain::{ContrastPreference, Settings, Theme};

use super::super::SHEET_KEY;
use super::super::backdrop::{BACKDROP_KEY, DRIFT_TASK};
use super::super::side_panel::{SIDE_PANEL_KEY, UP_NEXT_TAB_ID};
use super::backdrop::{expanded, fill};
use super::player;
use crate::shell::library::PAGE_AREA_KEY;
use crate::shell::sidebar::SIDEBAR_ID;
use crate::shell::test_support::{border_color, click, settle};
use crate::shell::title_bar::TITLE_BAR_BRAND_KEY;
use crate::{ActiveTheme, Appearance, ContrastLevel, Palette, contrast};

const VISIBLE: f32 = 3.0;

fn settings(theme: Theme) -> Settings {
    Settings {
        theme,
        contrast: ContrastPreference::Increased,
        ..Settings::default()
    }
}

fn palette(theme: Theme) -> Palette {
    let settings = settings(theme);
    ActiveTheme::new(
        Appearance::resolve(theme, false),
        settings.window_material,
        settings.accent,
        ContrastLevel::Increased,
    )
    .palette
}

#[test]
fn now_playing_has_a_plain_background() {
    for theme in [Theme::Light, Theme::Dark] {
        let (runtime, executor, _connector) = expanded(settings(theme));

        assert!(runtime.presented(BACKDROP_KEY).is_none(), "{theme:?}");
        assert!(!executor.pending_named(DRIFT_TASK), "{theme:?} drifts");
        assert_eq!(
            fill(&runtime, SHEET_KEY),
            Some(palette(theme).sheet_surface.into())
        );
    }
}

#[test]
fn now_playing_has_visible_lines_between_its_parts() {
    for theme in [Theme::Light, Theme::Dark] {
        let palette = palette(theme);
        for surface in [
            palette.sidebar_background,
            palette.surface,
            palette.sheet_surface,
            palette.sheet_panel,
        ] {
            assert!(contrast(palette.border, surface) >= VISIBLE, "{theme:?}");
        }
        let (runtime, _executor, _connector) = expanded(settings(theme));

        for key in [
            SIDEBAR_ID,
            TITLE_BAR_BRAND_KEY,
            PAGE_AREA_KEY,
            SIDE_PANEL_KEY,
        ] {
            assert_eq!(
                border_color(&runtime, key),
                Some(palette.border.into()),
                "{key} in {theme:?}"
            );
        }
    }
}

#[test]
fn the_playing_track_has_a_visible_border_in_the_queue() {
    for theme in [Theme::Light, Theme::Dark] {
        let palette = palette(theme);
        for surface in [palette.positive_surface, palette.sheet_panel] {
            assert!(contrast(palette.playing_accent, surface) >= VISIBLE);
        }
        let (mut runtime, _executor, _connector) = expanded(settings(theme));
        click(&mut runtime, UP_NEXT_TAB_ID);
        settle(&mut runtime);

        let border = runtime
            .elements()
            .into_iter()
            .find(|element| element.fill == palette.positive_surface.into())
            .and_then(|card| card.border_color);

        assert_eq!(border, Some(palette.playing_accent.into()), "{theme:?}");
    }
}

#[test]
fn the_backdrop_follows_the_contrast_of_the_system_while_open() {
    let (mut runtime, _executor, _connector) = expanded(Settings::default());
    assert!(runtime.presented(BACKDROP_KEY).is_some());

    for increased in [true, false] {
        runtime.set_system_increased_contrast(increased);
        settle(&mut runtime);
        runtime.frame(0.0);

        assert_eq!(runtime.presented(BACKDROP_KEY).is_none(), increased);
        assert_eq!(
            player(&runtime).map(|player| player.immersion().backdrop),
            Some(!increased)
        );
    }
}
