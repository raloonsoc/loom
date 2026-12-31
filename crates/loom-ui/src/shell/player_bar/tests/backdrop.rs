use std::sync::Arc;
use std::time::Duration;

use loom_domain::{
    AudioCodec, BitDepth, DecodedFormat, Hertz, MotionPreference, PlaybackEvent, PlaybackState,
    Settings, Theme, TrackId,
};
use rune::Runtime;

use super::super::backdrop::{BACKDROP_KEY, DRIFT_FRAME, DRIFT_KEY, DRIFT_TASK};
use super::super::format_badge::FORMAT_BADGE_KEY;
use super::super::sheet::SHEET_SLIDE;
use super::super::side_panel::{LYRICS_TAB_ID, SIDE_PANEL_KEY};
use super::super::tests::{
    EVENT_POLL_INTERVAL, FIRST_TRACK, SECOND_TRACK, advance, clocked_runtime, covered_tracks,
    player, start_track,
};
use super::super::view::EXPAND_KEY;
use super::super::{COLLAPSE_KEY, Sheet, TRACK_REVEAL, TRACK_REVEAL_KEY};
use crate::background::manual::ManualExecutor;
use crate::cover_cache::COLORS_TASK;
use crate::fixtures::{FakeConnector, FakeLibrary};
use crate::shell::Shell;
use crate::shell::album_page::PLAY_ID;
use crate::shell::library::PAGE_AREA_KEY;
use crate::shell::sidebar::{SEARCH_BUTTON_ID, SETTINGS_ENTRY_ID, SIDEBAR_ID};
use crate::shell::test_support::{
    backdrop_blur, border_color, click, pump, reset_view_renders, settle, view_renders,
};
use crate::shell::title_bar::{BREADCRUMB_ROOT_ID, TITLE_BAR_BRAND_KEY, TITLE_BAR_MAIN_KEY};
use crate::theme::{DARK, LIGHT, Veil, veil};

pub(super) type BackdropRuntime = (Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>);

const FADE_SETTLE: Duration = Duration::from_millis(1_000);
const DRIFT_SAMPLE: Duration = Duration::from_secs(1);
const HALF_SLIDE: Duration = Duration::from_millis(160);
const MARGIN_OF_ERROR: f32 = 0.001;

fn playing(settings: Settings) -> BackdropRuntime {
    let (mut runtime, executor, connector) =
        clocked_runtime(FakeLibrary::default().with_capture_covers(), settings);
    if let Ok(album) = loom_domain::AlbumId::try_from("album-0") {
        runtime.update(move |shell, _| shell.open_album(album));
    }
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    start_track(&mut runtime, &connector, covered_tracks());
    executor.advance(EVENT_POLL_INTERVAL);
    pump(&mut runtime, &executor);
    runtime.frame(0.0);
    (runtime, executor, connector)
}

pub(super) fn expanded(settings: Settings) -> BackdropRuntime {
    let (mut runtime, executor, connector) = playing(settings);
    click(&mut runtime, EXPAND_KEY);
    advance(&mut runtime, &executor, SHEET_SLIDE);
    click(&mut runtime, LYRICS_TAB_ID);
    settle(&mut runtime);
    advance(&mut runtime, &executor, FADE_SETTLE);
    pump(&mut runtime, &executor);
    runtime.frame(0.0);
    (runtime, executor, connector)
}

fn deliver(
    runtime: &mut Runtime<Shell>,
    executor: &ManualExecutor,
    connector: &FakeConnector,
    events: Vec<PlaybackEvent>,
) {
    for event in events {
        connector.emit(event);
    }
    executor.advance(EVENT_POLL_INTERVAL);
    pump(runtime, executor);
    settle(runtime);
    runtime.frame(0.0);
}

fn field(index: usize) -> String {
    format!("{DRIFT_KEY}-{index}")
}

fn field_top(runtime: &Runtime<Shell>, index: usize) -> Option<f32> {
    runtime.presented(&field(index)).map(|(rect, _)| rect[1])
}

fn run_drift(runtime: &mut Runtime<Shell>, executor: &ManualExecutor, duration: Duration) {
    let mut elapsed = Duration::ZERO;
    while elapsed < duration {
        runtime.frame(DRIFT_FRAME.as_secs_f64());
        executor.advance(DRIFT_FRAME);
        runtime.frame(0.0);
        elapsed += DRIFT_FRAME;
    }
}

fn assert_drift_stopped(runtime: &mut Runtime<Shell>, executor: &ManualExecutor) {
    executor.advance(DRIFT_FRAME);
    pump(runtime, executor);
    runtime.frame(0.0);
    assert!(
        !executor.pending_named(DRIFT_TASK),
        "the drift timer is stopped"
    );
}

fn cover_of(track: &str) -> Option<loom_domain::CoverArtId> {
    FakeLibrary::track_cover(&TrackId::try_from(track).ok()?).ok()
}

fn element(runtime: &Runtime<Shell>, key: &str) -> Option<rune::ElementInfo> {
    runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
}

pub(super) fn fill(runtime: &Runtime<Shell>, key: &str) -> Option<rune::Color> {
    element(runtime, key).map(|element| element.fill)
}

#[test]
fn the_backdrop_follows_the_playing_track_s_cover() {
    let (mut runtime, executor, connector) = expanded(Settings::default());
    assert!(runtime.presented(BACKDROP_KEY).is_some());
    assert_eq!(
        player(&runtime).and_then(|player| player.backdrop.shade_cover()),
        cover_of(FIRST_TRACK)
    );

    let second = TrackId::try_from(SECOND_TRACK);
    assert!(second.is_ok());
    if let Ok(second) = second {
        deliver(
            &mut runtime,
            &executor,
            &connector,
            vec![PlaybackEvent::TrackStarted(second)],
        );
    }
    for _ in 0..4 {
        advance(&mut runtime, &executor, EVENT_POLL_INTERVAL);
    }
    pump(&mut runtime, &executor);
    runtime.frame(0.0);

    assert_eq!(
        player(&runtime).and_then(|player| player.backdrop.shade_cover()),
        cover_of(SECOND_TRACK)
    );
}

#[test]
fn the_backdrop_fills_the_window_behind_the_sidebar() {
    let (runtime, _executor, _connector) = expanded(Settings::default());

    let backdrop = runtime.presented(BACKDROP_KEY).map(|(rect, _)| rect);
    let sidebar = runtime.presented(SIDEBAR_ID).map(|(rect, _)| rect);
    let level = player(&runtime).map_or(0.0, |player| player.immersion().level());

    assert!(
        (level - 1.0).abs() < f32::EPSILON,
        "the chrome turns translucent"
    );
    assert!(
        backdrop.zip(sidebar).is_some_and(|(backdrop, sidebar)| {
            let center = [sidebar[0] + sidebar[2] / 2.0, sidebar[1] + sidebar[3] / 2.0];
            center[0] >= backdrop[0]
                && center[0] <= backdrop[0] + backdrop[2]
                && center[1] >= backdrop[1]
                && center[1] <= backdrop[1] + backdrop[3]
        }),
        "{backdrop:?} covers {sidebar:?}"
    );
    assert!(
        runtime.presented(PLAY_ID).is_none(),
        "the page under the sheet stops rendering"
    );
}

#[test]
fn the_chrome_leaves_no_edges_over_the_backdrop() {
    let (runtime, _executor, _connector) = expanded(Settings::default());

    for key in [
        TITLE_BAR_BRAND_KEY,
        TITLE_BAR_MAIN_KEY,
        PAGE_AREA_KEY,
        SIDE_PANEL_KEY,
    ] {
        let element = element(&runtime, key);
        assert!(element.is_some(), "{key} is on screen");
        assert_eq!(
            element.map(|element| {
                let border = element.border_color.map_or(0.0, |border| border.a);
                (element.fill.a, border)
            }),
            Some((0.0, 0.0)),
            "{key} blends into the backdrop"
        );
    }
}

#[test]
fn the_sidebar_is_a_veil_that_blurs_nothing_over_the_backdrop() {
    for (theme, palette, share) in [
        (loom_domain::Theme::Light, LIGHT, 0.32),
        (loom_domain::Theme::Dark, DARK, 0.08),
    ] {
        let (runtime, _executor, _connector) = expanded(Settings {
            theme,
            ..Settings::default()
        });
        assert_eq!(
            fill(&runtime, SIDEBAR_ID),
            Some(rune::Color::WHITE.alpha(share))
        );
        assert_eq!(
            border_color(&runtime, SIDEBAR_ID),
            Some(veil(&palette, Veil::Faint).into())
        );
        assert!(backdrop_blur(&runtime, SIDEBAR_ID) <= f32::EPSILON);
    }
}

#[test]
fn the_sidebar_surfaces_turn_into_veils_over_the_backdrop() {
    let settings = Settings {
        theme: loom_domain::Theme::Light,
        ..Settings::default()
    };
    let (runtime, _executor, _connector) = expanded(settings);

    assert_eq!(
        fill(&runtime, crate::LibraryView::Home.entry_id()),
        Some(veil(&LIGHT, Veil::Strong).into())
    );
    assert_eq!(
        fill(&runtime, SEARCH_BUTTON_ID),
        Some(veil(&LIGHT, Veil::Faint).into())
    );
}

#[test]
fn the_backdrop_drifts_only_while_motion_is_allowed() {
    let (mut runtime, executor, _connector) = expanded(Settings::default());
    assert!(executor.pending_named(DRIFT_TASK), "the drift timer runs");
    let start = field_top(&runtime, 1);
    reset_view_renders();
    run_drift(&mut runtime, &executor, DRIFT_SAMPLE);
    let drifted = field_top(&runtime, 1);
    assert_eq!(view_renders(), 0, "the drift must not rebuild the view");

    runtime.update(|shell, _| {
        shell.change_settings(|settings| settings.motion = MotionPreference::Reduced);
    });
    settle(&mut runtime);
    assert_drift_stopped(&mut runtime, &executor);
    let still = field_top(&runtime, 1);
    reset_view_renders();
    run_drift(&mut runtime, &executor, DRIFT_SAMPLE);

    assert!(start.is_some());
    assert_ne!(drifted, start, "the field drifts");
    assert_eq!(field_top(&runtime, 1), still);
    assert_eq!(view_renders(), 0);
}

#[test]
fn the_backdrop_stays_while_the_next_cover_s_colours_load() {
    let (mut runtime, executor, connector) = expanded(Settings::default());
    executor.hold(COLORS_TASK);
    let second = TrackId::try_from(SECOND_TRACK);
    assert!(second.is_ok());
    if let Ok(second) = second {
        deliver(
            &mut runtime,
            &executor,
            &connector,
            vec![PlaybackEvent::TrackStarted(second)],
        );
    }
    for _ in 0..3 {
        advance(&mut runtime, &executor, EVENT_POLL_INTERVAL);
    }

    let current = player(&runtime);
    assert_eq!(
        current.and_then(|player| player.backdrop.shade_cover()),
        cover_of(FIRST_TRACK),
        "the previous colours stay on screen"
    );
    assert!(current.is_some_and(|player| player.immersion().backdrop));

    executor.release();
    for _ in 0..4 {
        advance(&mut runtime, &executor, EVENT_POLL_INTERVAL);
    }
    pump(&mut runtime, &executor);
    runtime.frame(0.0);
    assert_eq!(
        player(&runtime).and_then(|player| player.backdrop.shade_cover()),
        cover_of(SECOND_TRACK)
    );
}

#[test]
fn the_drift_never_runs_in_pause() {
    let (mut runtime, executor, connector) = expanded(Settings::default());
    run_drift(&mut runtime, &executor, DRIFT_SAMPLE);
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::StateChanged(PlaybackState::Paused)],
    );
    settle(&mut runtime);
    assert_drift_stopped(&mut runtime, &executor);
    let paused = field_top(&runtime, 1);
    reset_view_renders();
    run_drift(&mut runtime, &executor, DRIFT_SAMPLE);

    assert_eq!(field_top(&runtime, 1), paused, "the field holds still");
    assert_eq!(view_renders(), 0, "paused drawing stops");
}

#[test]
fn the_backdrop_stops_drifting_while_the_window_is_inactive() {
    let (mut runtime, executor, _connector) = expanded(Settings::default());
    runtime.window_focus(false);
    settle(&mut runtime);
    runtime.frame(0.0);
    assert_drift_stopped(&mut runtime, &executor);
    let still = field_top(&runtime, 1);
    reset_view_renders();
    run_drift(&mut runtime, &executor, DRIFT_SAMPLE);
    let unmoved = field_top(&runtime, 1);

    assert_eq!(unmoved, still, "the field holds still while inactive");
    assert_eq!(view_renders(), 0, "the inactive backdrop does not draw");

    runtime.window_focus(true);
    settle(&mut runtime);
    runtime.frame(0.0);
    assert!(
        executor.pending_named(DRIFT_TASK),
        "the drift timer resumes"
    );
    run_drift(&mut runtime, &executor, DRIFT_SAMPLE);
    let active = field_top(&runtime, 1);

    assert!(still.is_some());
    assert_ne!(active, still, "the drift resumes once the window is active");
}

#[test]
fn closing_the_sheet_stops_the_drift_timer() {
    let (mut runtime, executor, _connector) = expanded(Settings::default());
    assert!(executor.pending_named(DRIFT_TASK), "the drift timer runs");

    click(&mut runtime, COLLAPSE_KEY);
    advance(&mut runtime, &executor, SHEET_SLIDE);

    assert_drift_stopped(&mut runtime, &executor);
}

#[test]
fn the_veil_sits_behind_the_format_badge_over_the_backdrop()
-> Result<(), Box<dyn std::error::Error>> {
    let settings = Settings {
        theme: loom_domain::Theme::Light,
        ..Settings::default()
    };
    let (mut runtime, executor, connector) = expanded(settings);
    let track = TrackId::try_from(FIRST_TRACK)?;
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::StreamFormat {
            track,
            format: DecodedFormat {
                codec: Some(AudioCodec::Flac),
                sample_rate: Some(Hertz::try_from(44_100)?),
                bit_depth: Some(BitDepth::try_from(16)?),
                surround: None,
            },
        }],
    );

    assert_eq!(
        fill(&runtime, FORMAT_BADGE_KEY),
        Some(veil(&LIGHT, Veil::Faint).into())
    );
    Ok(())
}

#[test]
fn collapsing_the_sheet_does_not_replay_the_track_reveal() {
    let (mut runtime, executor, _connector) = expanded(Settings::default());
    advance(&mut runtime, &executor, TRACK_REVEAL);
    let settled = reveal_offset(&runtime);

    click(&mut runtime, COLLAPSE_KEY);

    assert!(settled.is_some());
    assert_eq!(reveal_offset(&runtime), settled);
}

fn reveal_offset(runtime: &Runtime<Shell>) -> Option<f32> {
    let sheet = runtime.presented(super::super::SHEET_KEY)?.0[1];
    runtime
        .presented(TRACK_REVEAL_KEY)
        .map(|(reveal, _)| reveal[1] - sheet)
}

#[test]
fn collapsing_through_the_sidebar_after_drifting_slides_out() {
    for key in [SETTINGS_ENTRY_ID, "sidebar-albums"] {
        let (mut runtime, executor, _connector) = expanded(Settings::default());
        run_drift(&mut runtime, &executor, Duration::from_secs(2));
        runtime.update(|shell, tx| {
            if key == SETTINGS_ENTRY_ID {
                shell.open_settings(crate::SettingsSection::default(), tx);
            } else {
                shell.show_view(crate::LibraryView::Albums, tx);
            }
        });
        runtime.frame(0.0);
        let start = player(&runtime).map_or(0.0, |player| player.immersion().level());
        assert!(start > 0.5, "{key} starts from the open sheet: {start}");
        advance(&mut runtime, &executor, HALF_SLIDE);
        let halfway = player(&runtime).map_or(0.0, |player| player.immersion().level());
        assert!(
            halfway > 0.0 && halfway < start,
            "{key} slides out: {halfway}"
        );
    }
}

#[test]
fn halfway_through_closing_the_backdrop_is_fading_out() {
    let (mut runtime, executor, _connector) = expanded(Settings::default());
    let open = player(&runtime).map_or(0.0, |player| player.immersion().level());

    click(&mut runtime, COLLAPSE_KEY);
    advance(&mut runtime, &executor, HALF_SLIDE);
    let halfway = player(&runtime).map_or(0.0, |player| player.immersion().level());

    assert!((open - 1.0).abs() < MARGIN_OF_ERROR, "{open}");
    assert!(halfway > 0.0 && halfway < open, "{halfway}");
}

#[test]
fn with_reduced_motion_the_sheet_closes_at_once() {
    let settings = Settings {
        motion: MotionPreference::Reduced,
        ..Settings::default()
    };
    let (mut runtime, _executor, _connector) = expanded(settings);
    assert!(runtime.presented(super::super::SHEET_KEY).is_some());

    click(&mut runtime, COLLAPSE_KEY);
    runtime.frame(0.0);

    assert!(runtime.presented(super::super::SHEET_KEY).is_none());
    assert_eq!(
        player(&runtime).map_or(1.0, |player| player.immersion().level()),
        0.0
    );
}

#[test]
fn without_a_cover_the_sheet_stays_opaque_over_opaque_chrome() {
    let settings = Settings {
        theme: loom_domain::Theme::Light,
        ..Settings::default()
    };
    let (mut runtime, executor, connector) = clocked_runtime(FakeLibrary::default(), settings);
    start_track(&mut runtime, &connector, super::default_tracks());
    executor.advance(EVENT_POLL_INTERVAL);
    pump(&mut runtime, &executor);
    runtime.frame(0.0);
    click(&mut runtime, EXPAND_KEY);
    advance(&mut runtime, &executor, SHEET_SLIDE);

    assert_eq!(
        player(&runtime).map_or(1.0, |player| player.immersion().level()),
        0.0
    );
    assert!(runtime.presented(BACKDROP_KEY).is_none());
    assert_eq!(
        fill(&runtime, super::super::SHEET_KEY),
        Some(LIGHT.sheet_surface.into())
    );
    assert_eq!(
        player(&runtime).map(|player| player.sheet),
        Some(Sheet::Open)
    );
}

#[test]
fn secondary_text_darkens_over_the_backdrop_in_light_mode() {
    let settings = Settings {
        theme: Theme::Light,
        ..Settings::default()
    };
    let (closed, _executor, _connector) = playing(settings);
    let window = closed.state.ambience.themes();
    assert_eq!(
        text_color_in(&closed, SEARCH_BUTTON_ID),
        window.map(|themes| themes.window.palette.muted_text.into())
    );

    let (open, _executor, _connector) = expanded(settings);
    let over_backdrop = Some(LIGHT.backdrop_ink.muted_text.into());
    assert_eq!(text_color_in(&open, BREADCRUMB_ROOT_ID), over_backdrop);
    assert_eq!(text_color_in(&open, SEARCH_BUTTON_ID), over_backdrop);
}

fn text_color_in(runtime: &Runtime<Shell>, key: &str) -> Option<rune::Color> {
    runtime
        .elements()
        .into_iter()
        .find(|element| element.text.is_some() && element.path.contains(key))
        .and_then(|element| element.text_color)
}
