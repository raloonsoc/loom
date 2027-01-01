use std::sync::Arc;

use loom_domain::{ContrastPreference, PlaybackState, Settings, SidebarMode, Theme};
use rune::{BlurPolicy, ElementInfo, RenderTier, Runtime, TitlebarAction};

use super::Shell;
use super::notice::NOTICE_KEY;
use super::player_bar::tests::{play_first, tick};
use super::sidebar::LibraryView;
use super::test_support::{
    albums_settings, backdrop_blur, click, open_library, open_library_on_frame, pump,
    require_fixture, settle,
};
use super::title_bar::window_frame::WindowFrame;
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeConnector, FakeLibrary};

const PANEL: &str = "sidebar";
const BAR: &str = "player-bar";
const BRAND: &str = "title-bar-brand";
const MAIN: &str = "title-bar-main";
const PAGE: &str = "page-area";
const LAYER: &str = "page-layer";
const PICTURE: &str = "page-picture";
const ALBUM: &str = "album-page";
const ALBUM_TILE: &str = "album-0";
const FIRST_TRACK: &str = "album-track-0";
const SECOND_TRACK: &str = "album-track-1";
const HEADER_STRIP: &str = "page-header-strip";
const FRAMES: [WindowFrame; 2] = [WindowFrame::Macos, WindowFrame::OwnControls];
const ALBUMS: usize = 60;
const FAR: f32 = 100_000.0;
const IN_THE_PAGE: (f32, f32) = (900.0, 400.0);
const PANEL_BRAND: (f32, f32) = (200.0, 26.0);
const EMPTY_PANEL: (f32, f32) = (120.0, 58.0);
const TITLE_BAR_MIDDLE: (f32, f32) = (700.0, 26.0);
const TITLE_BAR_BOTTOM: f32 = 52.0;
const TOLERANCE: f32 = 1.0;

type Opened = (Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>);

fn compact() -> Settings {
    Settings {
        sidebar: SidebarMode::Compact,
        ..albums_settings()
    }
}

fn open(settings: Settings) -> Opened {
    require_fixture(open_library(
        FakeLibrary::with_albums(ALBUMS).with_long_pages(),
        settings,
    ))
}

fn playing(settings: Settings) -> Opened {
    let (mut runtime, executor, connector) = open(settings);
    play_first(&mut runtime, &connector, PlaybackState::Playing);
    tick(&mut runtime, &executor);
    settle(&mut runtime);
    (runtime, executor, connector)
}

fn album(settings: Settings) -> Opened {
    let (mut runtime, executor, connector) = playing(settings);
    click(&mut runtime, ALBUM_TILE);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    (runtime, executor, connector)
}

fn found(runtime: &Runtime<Shell>, key: &str) -> Option<ElementInfo> {
    runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
}

fn rect(runtime: &Runtime<Shell>, key: &str) -> [f32; 4] {
    require_fixture(found(runtime, key)).rect
}

fn pressed(runtime: &mut Runtime<Shell>, (x, y): (f32, f32)) -> Option<TitlebarAction> {
    runtime.pointer_move(x, y);
    runtime.pointer_down(x, y);
    runtime.pointer_move(x + 30.0, y);
    let action = runtime.take_titlebar_action();
    runtime.pointer_up(x + 30.0, y);
    runtime.frame(0.0);
    action
}

#[test]
fn the_sidebar_floats_and_the_page_starts_beside_it() {
    for frame in FRAMES {
        for (settings, width) in [(albums_settings(), 224.0), (compact(), 84.0)] {
            let (runtime, _executor, _connector) = require_fixture(open_library_on_frame(
                frame,
                FakeLibrary::default(),
                settings,
            ));
            let page = 8.0 + width + 8.0;

            assert_eq!(rect(&runtime, PANEL), [8.0, 8.0, width, 784.0], "{frame:?}");
            assert_eq!(
                rect(&runtime, PAGE),
                [page, 52.0, 1280.0 - page, 748.0],
                "{frame:?}"
            );
            assert_eq!(
                rect(&runtime, MAIN),
                [page, 0.0, 1280.0 - page, 52.0],
                "{frame:?}"
            );
            assert_eq!(rect(&runtime, LAYER), [0.0, 0.0, 1280.0, 800.0]);
            let brand = rect(&runtime, BRAND);
            assert!(brand[0] >= 8.0 && brand[1] >= 8.0, "{brand:?}");
            assert!(brand[0] + brand[2] <= 8.0 + width, "{brand:?}");
        }
    }
}

#[test]
fn the_player_keeps_the_same_gap_as_the_sidebar() {
    for (settings, left) in [(albums_settings(), 240.0), (compact(), 100.0)] {
        let (runtime, _executor, _connector) = playing(settings);
        let [x, y, width, height] = rect(&runtime, BAR);

        assert!((x - left).abs() <= TOLERANCE, "{x}");
        assert!((x + width - 1272.0).abs() <= TOLERANCE, "{x} {width}");
        assert!((y + height - 792.0).abs() <= TOLERANCE, "{y} {height}");
        let corners = [PANEL, BAR].map(|key| require_fixture(found(&runtime, key)).radius);
        assert_eq!(corners.map(f32::to_bits), [18.0_f32.to_bits(); 2]);
    }
}

#[test]
fn both_pieces_are_glass_in_an_opaque_window() {
    for theme in [Theme::Light, Theme::Dark] {
        let (runtime, _executor, _connector) = playing(Settings {
            theme,
            ..albums_settings()
        });
        for key in [PANEL, BAR] {
            let fill = require_fixture(found(&runtime, key)).fill;
            assert!(fill.a > 0.0 && fill.a < 1.0, "{key} {fill:?}");
            assert!(backdrop_blur(&runtime, key) > 0.0, "{key}");
        }
    }
}

#[test]
fn reduced_transparency_and_increased_contrast_make_both_pieces_solid() {
    let (mut reduced, _executor, _connector) = playing(albums_settings());
    reduced.set_system_reduced_transparency(true);
    settle(&mut reduced);
    let (contrasted, _executor, _connector) = playing(Settings {
        contrast: ContrastPreference::Increased,
        ..albums_settings()
    });

    for (name, runtime) in [("transparency", &reduced), ("contrast", &contrasted)] {
        for key in [PANEL, BAR] {
            let fill = require_fixture(found(runtime, key)).fill;
            assert!(fill.a >= 1.0, "{key} with {name}: {fill:?}");
        }
    }
}

#[test]
fn only_a_computer_without_a_graphics_card_draws_solid_glass() {
    let (mut runtime, _executor, _connector) = playing(albums_settings());
    assert_eq!(runtime.blur_policy(), BlurPolicy::Auto);
    for (tier, solid) in [
        (RenderTier::HardwareGpu, false),
        (RenderTier::SoftwareGpu, true),
        (RenderTier::SoftwareCpu, true),
        (RenderTier::HardwareGpu, false),
    ] {
        runtime.set_render_tier(Some(tier));
        runtime.update(|shell, _| shell.show_notice(NOTICE_KEY));
        settle(&mut runtime);
        for key in [PANEL, BAR] {
            let fill = require_fixture(found(&runtime, key)).fill;
            assert_eq!(fill.a >= 1.0, solid, "{key} with {tier:?}: {fill:?}");
        }
        for key in [PANEL, BAR, NOTICE_KEY] {
            let blurred = backdrop_blur(&runtime, key) > 0.0;
            assert_eq!(blurred, !solid, "{key} with {tier:?}");
        }
    }
}

#[test]
fn the_picture_of_an_album_crosses_the_window_and_its_content_does_not() {
    for (settings, left) in [(albums_settings(), 240.0), (compact(), 100.0)] {
        let (runtime, _executor, _connector) = album(settings);
        let picture = rect(&runtime, PICTURE);
        assert_eq!(&picture[..3], &[0.0, 0.0, 1280.0]);
        let content = rect(&runtime, ALBUM);
        assert!((content[0] - left).abs() <= TOLERANCE, "{content:?}");
        let track = rect(&runtime, FIRST_TRACK);
        assert!((track[0] - left - 40.0).abs() <= TOLERANCE, "{track:?}");
    }
}

#[test]
fn the_way_back_is_as_strong_as_the_title() {
    let color = |runtime: &Runtime<Shell>, words: &str, below: f32| {
        let text = runtime
            .elements()
            .into_iter()
            .filter(|element| element.rect[1] >= below && element.rect[0] > 240.0)
            .find(|element| element.text.as_deref() == Some(words));
        require_fixture(text).text_color
    };
    let (mut runtime, executor, _connector) = album(albums_settings());
    for contrast in [ContrastPreference::Standard, ContrastPreference::Increased] {
        runtime.update(|shell, _| shell.settings.contrast = contrast);
        pump(&mut runtime, &executor);
        settle(&mut runtime);
        let title = color(&runtime, "Album 00000", TITLE_BAR_BOTTOM);
        assert_eq!(color(&runtime, "Albums", 0.0), title, "{contrast:?}");
    }
}

#[test]
fn the_window_moves_from_the_panel_and_from_the_title_bar() {
    for settings in [albums_settings(), compact()] {
        let compact = settings.sidebar.is_compact();
        let (mut runtime, _executor, _connector) = album(settings);
        let brand = if compact {
            (rect(&runtime, BRAND)[0] + TOLERANCE, PANEL_BRAND.1)
        } else {
            PANEL_BRAND
        };
        for point in [brand, TITLE_BAR_MIDDLE] {
            assert_eq!(
                pressed(&mut runtime, point),
                Some(TitlebarAction::Drag),
                "{point:?}"
            );
        }
    }
}

#[test]
fn nothing_under_the_panel_or_the_title_bar_can_be_pressed_or_scrolled() {
    let (mut runtime, executor, _connector) = album(albums_settings());
    let rest = rect(&runtime, SECOND_TRACK)[1];
    runtime.wheel(EMPTY_PANEL.0, EMPTY_PANEL.1, -200.0);
    settle(&mut runtime);
    assert!((rect(&runtime, SECOND_TRACK)[1] - rest).abs() <= TOLERANCE);

    runtime.wheel(
        IN_THE_PAGE.0,
        IN_THE_PAGE.1,
        TITLE_BAR_MIDDLE.1 - rest - 10.0,
    );
    settle(&mut runtime);
    let track = rect(&runtime, SECOND_TRACK);
    assert!(
        track[1] < TITLE_BAR_MIDDLE.1 && track[1] + track[3] > TITLE_BAR_MIDDLE.1,
        "the song is under the title bar: {track:?}"
    );
    let playing = |runtime: &Runtime<Shell>| {
        runtime
            .state
            .browser()
            .and_then(|browser| browser.player.as_ref()?.current())
            .map(|track| track.id.clone())
    };
    let before = playing(&runtime);
    let action = pressed(&mut runtime, TITLE_BAR_MIDDLE);
    pump(&mut runtime, &executor);

    assert_eq!(action, Some(TitlebarAction::Drag));
    assert_eq!(playing(&runtime), before);
}

#[test]
fn the_title_bar_is_covered_before_the_songs_reach_it() {
    let (mut runtime, _executor, _connector) = album(albums_settings());
    let strip = |runtime: &Runtime<Shell>| {
        let strip = require_fixture(found(runtime, HEADER_STRIP));
        (strip.rect, strip.opacity)
    };
    let hidden = strip(&runtime).1;
    assert!(hidden <= f32::EPSILON, "{hidden}");
    let title = rect(&runtime, ALBUM)[1];
    assert!((title - TITLE_BAR_BOTTOM).abs() <= TOLERANCE, "{title}");

    runtime.wheel(IN_THE_PAGE.0, IN_THE_PAGE.1, -260.0);
    settle(&mut runtime);
    let (place, shown) = strip(&runtime);

    assert_eq!(place, [0.0, 0.0, 1280.0, TITLE_BAR_BOTTOM]);
    assert!(shown >= 1.0, "{shown}");
}

#[test]
fn no_row_shows_in_the_gap_under_the_player() {
    for show in [None, Some(LibraryView::Albums), Some(LibraryView::Home)] {
        let (mut runtime, executor, _connector) = album(albums_settings());
        if let Some(view) = show {
            runtime.update(move |shell, tx| shell.show_view(view, tx));
            pump(&mut runtime, &executor);
            settle(&mut runtime);
        }
        let [_, top, _, height] = rect(&runtime, BAR);
        let elements = runtime.elements();
        let drawn = |element: &ElementInfo| {
            let [_, top, width, height] = element.visible;
            if width > 0.0 && height > 0.0 {
                top + height
            } else {
                0.0
            }
        };
        let lowest = elements
            .iter()
            .filter(|element| element.scrolling || element.scroll_axes[1])
            .filter(|element| element.rect[0] < IN_THE_PAGE.0)
            .filter(|element| element.rect[0] + element.rect[2] > IN_THE_PAGE.0)
            .map(drawn)
            .fold(0.0, f32::max);
        assert!(lowest > top, "{show:?} passes under the player: {lowest}");
        assert!(lowest <= top + height - 18.0, "{show:?}: {lowest}");
    }
}

#[test]
fn the_last_row_of_every_page_can_be_scrolled_above_the_player() {
    for view in LibraryView::ALL {
        let (mut runtime, executor, _connector) = playing(albums_settings());
        runtime.update(move |shell, tx| shell.show_view(view, tx));
        pump(&mut runtime, &executor);
        settle(&mut runtime);
        for _ in 0..4 {
            runtime.wheel(IN_THE_PAGE.0, IN_THE_PAGE.1, -FAR);
            pump(&mut runtime, &executor);
            settle(&mut runtime);
        }
        let bar = rect(&runtime, BAR);
        let elements = runtime.elements();
        let inside = |mut at: usize| loop {
            let Some(element) = elements.get(at) else {
                return false;
            };
            if element.key.as_deref() == Some(LAYER) {
                return true;
            }
            let Some(parent) = element.parent else {
                return false;
            };
            at = parent;
        };
        let lowest = elements
            .iter()
            .enumerate()
            .filter(|(at, element)| element.text.is_some() && inside(*at))
            .map(|(_, element)| element.rect[1] + element.rect[3])
            .fold(0.0, f32::max);
        assert!(lowest > 0.0, "{view:?} has text");
        assert!(lowest <= bar[1], "{view:?}: {lowest} {bar:?}");
    }
}
