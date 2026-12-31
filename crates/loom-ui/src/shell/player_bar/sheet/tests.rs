use std::sync::Arc;

use loom_audio::Command;
use loom_domain::{
    AudioCodec, BitDepth, ContrastPreference, DecodedFormat, Hertz, MotionPreference,
    PlaybackEvent, PlaybackState, Settings, Track, TrackId,
};
use rune::Runtime;

use super::super::format_badge::FORMAT_BADGE_KEY;
use super::super::output_picker::{OUTPUT_CHIP_KEY, OUTPUT_MENU_KEY, OUTPUT_OPTION_PREFIX};
use super::super::side_panel::SIDE_PANEL_KEY;
use super::super::tests::{
    FIRST_TRACK, SECOND_TRACK, advance, clocked_runtime, default_tracks, last_command, start_track,
    tick,
};
use super::super::up_next::row_key;
use super::super::view::{BAR_KEY, PROGRESS_KEY, TOGGLE_KEY};
use super::*;
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FIRST_ALBUM_TITLE, FakeConnector, FakeLibrary};
use crate::shell::Shell;
use crate::shell::album_page::FILTER_ID;
use crate::shell::test_support::{click, pump, settle};
use crate::shell::title_bar::BREADCRUMB_ROOT_ID;

mod divider;
mod favorite;

const NARROW_WINDOW: (f32, f32) = (960.0, 800.0);
const FULL_SCREEN: (f32, f32) = (1920.0, 1080.0);
const WIDE: (f32, f32) = (1600.0, 900.0);
const ULTRAWIDE: (f32, f32) = (3440.0, 1440.0);
const TALL: (f32, f32) = (1280.0, 1600.0);
const NOTICEABLE_GROWTH: f32 = 1.2;

type SheetRuntime = (Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>);

fn playing(library: FakeLibrary, settings: Settings, tracks: Vec<Track>) -> SheetRuntime {
    let (mut runtime, executor, connector) = clocked_runtime(library, settings);
    if let Ok(album) = loom_domain::AlbumId::try_from("album-0") {
        runtime.update(move |shell, _| shell.open_album(album));
    }
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    start_track(&mut runtime, &connector, tracks);
    tick(&mut runtime, &executor);
    runtime.frame(0.0);
    (runtime, executor, connector)
}

const NEAR_LEFT_END: f32 = 0.1;
const NEAR_RIGHT_END: f32 = 0.9;
const SMALL_WINDOW: (f32, f32) = (960.0, 600.0);

fn expanded() -> SheetRuntime {
    expanded_with(default_tracks(), Settings::default())
}

fn expanded_with(tracks: Vec<Track>, settings: Settings) -> SheetRuntime {
    let (mut runtime, executor, connector) = playing(FakeLibrary::default(), settings, tracks);
    click(&mut runtime, super::super::view::EXPAND_KEY);
    advance(&mut runtime, &executor, SHEET_SLIDE);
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
    executor.advance(super::super::tests::EVENT_POLL_INTERVAL);
    pump(runtime, executor);
    settle(runtime);
    runtime.frame(0.0);
}

fn breadcrumb(runtime: &Runtime<Shell>) -> Option<String> {
    runtime.state.breadcrumb().and_then(|crumb| crumb.leaf)
}

#[test]
fn the_expand_button_opens_the_sheet_and_hides_the_bar() {
    let (runtime, _executor, _connector) = expanded();

    assert!(runtime.presented(SHEET_KEY).is_some(), "the sheet shows");
    assert!(
        runtime.presented(BAR_KEY).is_none(),
        "the bar is replaced by the sheet"
    );
    assert_eq!(breadcrumb(&runtime), Some(NOW_PLAYING_LABEL.to_owned()));
}

#[test]
fn the_title_bar_album_filter_hides_while_the_sheet_is_open() {
    let (mut runtime, executor, _connector) = playing(
        FakeLibrary::default(),
        Settings::default(),
        default_tracks(),
    );
    assert!(
        runtime.presented(FILTER_ID).is_some(),
        "the album filter shows in the title bar"
    );

    click(&mut runtime, super::super::view::EXPAND_KEY);
    advance(&mut runtime, &executor, SHEET_SLIDE);
    assert!(runtime.presented(FILTER_ID).is_none());

    click(&mut runtime, COLLAPSE_KEY);
    advance(&mut runtime, &executor, SHEET_SLIDE);
    assert!(runtime.presented(FILTER_ID).is_some());
}

#[test]
fn the_sheet_shows_the_format_the_engine_decodes() -> Result<(), Box<dyn std::error::Error>> {
    let (mut runtime, executor, connector) = expanded();
    assert!(
        runtime.presented(FORMAT_BADGE_KEY).is_none(),
        "nothing is known about the format yet"
    );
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

    assert!(runtime.presented(FORMAT_BADGE_KEY).is_some());
    Ok(())
}

#[test]
fn the_audio_quality_sits_between_the_two_times() -> Result<(), Box<dyn std::error::Error>> {
    let (runtime, _executor, _connector) = expanded_with_a_queue()?;

    let quality = drawn(&runtime, FORMAT_BADGE_KEY);
    let progress = drawn(&runtime, PROGRESS_KEY);
    let toggle = drawn(&runtime, TOGGLE_KEY);
    let middle = |rect: [f32; 4]| rect[0] + rect[2] / 2.0;

    assert!((middle(quality) - middle(progress)).abs() <= 1.0);
    assert!(quality[1] >= progress[1] + progress[3]);
    assert!(quality[1] + quality[3] <= toggle[1]);
    Ok(())
}

#[test]
fn the_side_panel_has_a_box_only_with_increased_contrast() {
    for contrast in [ContrastPreference::Standard, ContrastPreference::Increased] {
        let settings = Settings {
            contrast,
            ..Settings::default()
        };
        let (runtime, _executor, _connector) = expanded_with(default_tracks(), settings);

        let filled = runtime
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some(SIDE_PANEL_KEY))
            .is_some_and(|panel| panel.fill.a > 0.0);

        assert_eq!(filled, contrast == ContrastPreference::Increased);
    }
}

#[test]
fn the_sheet_output_chip_opens_the_floating_output_menu() {
    let (mut runtime, executor, _connector) = expanded();

    click(&mut runtime, OUTPUT_CHIP_KEY);
    pump(&mut runtime, &executor);
    runtime.frame(0.0);

    assert!(runtime.presented(OUTPUT_MENU_KEY).is_some());
    assert!(
        runtime
            .presented(&format!("{OUTPUT_OPTION_PREFIX}-0"))
            .is_some()
    );
}

fn open_output_menu_at(
    runtime: &mut Runtime<Shell>,
    executor: &ManualExecutor,
    across: f32,
) -> [f32; 4] {
    let Some(([x, y, width, height], _)) = runtime.presented(OUTPUT_CHIP_KEY) else {
        unreachable!("the output button is drawn");
    };
    let point = (x + width * across, y + height * 0.5);
    runtime.pointer_down(point.0, point.1);
    runtime.pointer_up(point.0, point.1);
    runtime.frame(0.0);
    pump(runtime, executor);
    settle(runtime);
    runtime.frame(0.0);
    let Some((menu, _)) = runtime.presented(OUTPUT_MENU_KEY) else {
        unreachable!("the output menu is open");
    };
    menu
}

#[test]
fn the_output_menu_lands_in_the_same_place_wherever_its_button_is_pressed() {
    let (mut runtime, executor, _connector) = expanded();

    let left = open_output_menu_at(&mut runtime, &executor, NEAR_LEFT_END);
    runtime.update(|shell, _| shell.close_output_picker());
    settle(&mut runtime);
    let right = open_output_menu_at(&mut runtime, &executor, NEAR_RIGHT_END);

    assert_eq!(left, right);
}

#[test]
fn the_output_menu_stays_inside_a_small_window() {
    let (mut runtime, executor, _connector) = expanded();
    runtime.set_viewport(SMALL_WINDOW, 1.0);
    settle(&mut runtime);
    runtime.update(|_, tx| tx.scroll_into_view(OUTPUT_CHIP_KEY));
    settle(&mut runtime);

    let [x, y, width, height] = open_output_menu_at(&mut runtime, &executor, NEAR_RIGHT_END);

    assert!(x >= 0.0 && y >= 0.0, "{x},{y}");
    assert!(x + width <= SMALL_WINDOW.0 && y + height <= SMALL_WINDOW.1);
}

#[test]
fn the_sheet_play_button_toggles_playback() {
    let (mut runtime, _executor, connector) = expanded();

    click(&mut runtime, TOGGLE_KEY);

    assert_eq!(last_command(&connector), Some(Command::Pause));
}

#[test]
fn the_collapse_button_slides_the_sheet_away_and_shows_the_bar() {
    let (mut runtime, executor, _connector) = expanded();

    click(&mut runtime, COLLAPSE_KEY);
    assert!(
        runtime.presented(SHEET_KEY).is_some(),
        "the sheet slides out"
    );
    advance(&mut runtime, &executor, SHEET_SLIDE);

    assert!(runtime.presented(SHEET_KEY).is_none());
    assert!(runtime.presented(BAR_KEY).is_some());
    assert_eq!(breadcrumb(&runtime), Some(FIRST_ALBUM_TITLE.to_owned()));
}

#[test]
fn the_breadcrumb_root_collapses_the_sheet() {
    let (mut runtime, executor, _connector) = expanded();

    click(&mut runtime, BREADCRUMB_ROOT_ID);
    advance(&mut runtime, &executor, SHEET_SLIDE);

    assert!(runtime.presented(SHEET_KEY).is_none());
}

#[test]
fn finishing_the_queue_closes_the_sheet() {
    let (mut runtime, executor, connector) = expanded();

    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![
            PlaybackEvent::QueueFinished,
            PlaybackEvent::StateChanged(PlaybackState::Stopped),
        ],
    );

    assert!(runtime.presented(SHEET_KEY).is_none());
}

#[test]
fn the_next_track_rises_into_place() {
    let (mut runtime, executor, connector) = expanded();
    advance(&mut runtime, &executor, TRACK_REVEAL);
    let settled = runtime.presented(TRACK_REVEAL_KEY);

    let second = TrackId::try_from(SECOND_TRACK);
    assert!(second.is_ok());
    if let Ok(second) = second {
        connector.emit(PlaybackEvent::TrackStarted(second));
        executor.advance(super::super::tests::EVENT_POLL_INTERVAL);
        pump(&mut runtime, &executor);
        runtime.frame(0.0);
    }
    let entering = runtime.presented(TRACK_REVEAL_KEY);
    advance(&mut runtime, &executor, TRACK_REVEAL);

    assert!(settled.is_some());
    assert!(
        entering
            .zip(settled)
            .is_some_and(|(entering, settled)| entering.0[1] > settled.0[1]),
        "the reveal starts below its place"
    );
    assert_eq!(runtime.presented(TRACK_REVEAL_KEY), settled);
}

#[test]
fn with_reduced_motion_the_next_track_is_in_place_at_once() {
    let settings = Settings {
        motion: MotionPreference::Reduced,
        ..Settings::default()
    };
    let (mut runtime, executor, connector) =
        playing(FakeLibrary::default(), settings, default_tracks());
    click(&mut runtime, super::super::view::EXPAND_KEY);
    runtime.frame(SHEET_SLIDE.as_secs_f64());
    settle(&mut runtime);
    let settled = runtime.presented(TRACK_REVEAL_KEY);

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

    assert!(settled.is_some());
    assert_eq!(runtime.presented(TRACK_REVEAL_KEY), settled);
}

#[test]
fn the_sheet_title_stays_inside_a_narrow_playing_column() {
    let (mut runtime, _executor, _connector) = expanded();
    runtime.set_viewport(NARROW_WINDOW, 1.0);
    settle(&mut runtime);

    let column = runtime.presented(PLAYING_COLUMN_KEY);
    let titles = [
        super::super::SHEET_TITLE_MARQUEE_KEY,
        super::super::SHEET_SUBTITLE_MARQUEE_KEY,
    ]
    .map(|key| runtime.presented(key));

    assert!(column.is_some(), "the playing column shows");
    if let Some((column, _)) = column {
        for title in titles {
            assert!(
                title.is_some_and(|(title, _)| title[0] + title[2] <= column[0] + column[2]),
                "{title:?} overflows {column:?}"
            );
        }
    }
}

fn drawn(runtime: &Runtime<Shell>, key: &str) -> [f32; 4] {
    let Some((rect, _)) = runtime.presented(key) else {
        unreachable!("{key} is drawn");
    };
    rect
}

fn expanded_with_a_queue() -> Result<SheetRuntime, Box<dyn std::error::Error>> {
    let (mut runtime, executor, connector) = expanded();
    let track = TrackId::try_from(FIRST_TRACK)?;
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![
            PlaybackEvent::QueueChanged {
                current: Some(track.clone()),
                played: Vec::new(),
                upcoming: vec![TrackId::try_from(SECOND_TRACK)?],
            },
            PlaybackEvent::StreamFormat {
                track,
                format: DecodedFormat {
                    codec: Some(AudioCodec::Flac),
                    sample_rate: Some(Hertz::try_from(44_100)?),
                    bit_depth: Some(BitDepth::try_from(16)?),
                    surround: None,
                },
            },
        ],
    );
    Ok((runtime, executor, connector))
}

fn sheet_parts(runtime: &Runtime<Shell>) -> [[f32; 4]; 4] {
    [
        drawn(runtime, SHEET_COVER_KEY),
        drawn(runtime, TOGGLE_KEY),
        drawn(runtime, SIDE_PANEL_KEY),
        drawn(runtime, &row_key(0)),
    ]
}

#[test]
fn now_playing_grows_with_a_full_screen_window() -> Result<(), Box<dyn std::error::Error>> {
    let (mut runtime, _executor, _connector) = expanded_with_a_queue()?;
    let usual = sheet_parts(&runtime);

    runtime.set_viewport(FULL_SCREEN, 1.0);
    settle(&mut runtime);
    let grown = sheet_parts(&runtime);

    for (usual, grown) in usual.into_iter().zip(grown) {
        let growth = grown[3] / usual[3];
        assert!(
            growth > NOTICEABLE_GROWTH,
            "{usual:?} only became {grown:?}"
        );
    }
    assert!(grown[2][2] / usual[2][2] > NOTICEABLE_GROWTH);
    Ok(())
}

#[test]
fn a_wide_window_goes_to_the_side_panel_and_not_to_the_margins()
-> Result<(), Box<dyn std::error::Error>> {
    let (mut runtime, _executor, _connector) = expanded_with_a_queue()?;
    let parts = |runtime: &Runtime<Shell>| {
        let column = drawn(runtime, PLAYING_COLUMN_KEY);
        let cover = drawn(runtime, SHEET_COVER_KEY);
        let panel = drawn(runtime, SIDE_PANEL_KEY);
        (cover[0] - column[0], panel[2])
    };
    let (usual_margin, usual_panel) = parts(&runtime);

    runtime.set_viewport(WIDE, 1.0);
    settle(&mut runtime);
    let (margin, panel) = parts(&runtime);

    assert!(panel / usual_panel > NOTICEABLE_GROWTH, "{panel}");
    assert!(
        panel - usual_panel > 2.0 * (margin - usual_margin),
        "{margin} beside the cover and {panel} for the panel"
    );
    Ok(())
}

#[test]
fn a_grown_now_playing_still_fits_the_window() -> Result<(), Box<dyn std::error::Error>> {
    let (mut runtime, _executor, _connector) = expanded_with_a_queue()?;

    for window in [WIDE, FULL_SCREEN, ULTRAWIDE, TALL] {
        runtime.set_viewport(window, 1.0);
        settle(&mut runtime);

        let column = drawn(&runtime, PLAYING_COLUMN_KEY);
        let cover = drawn(&runtime, SHEET_COVER_KEY);
        let chip = drawn(&runtime, OUTPUT_CHIP_KEY);
        assert!(runtime.presented(FORMAT_BADGE_KEY).is_some());
        assert!(cover[1] >= column[1], "{window:?}: {cover:?} in {column:?}");
        assert!(chip[1] + chip[3] <= window.1, "{window:?}: {chip:?}");
        assert!(
            cover[0] >= column[0] && cover[0] + cover[2] <= column[0] + column[2],
            "{window:?}: {cover:?} in {column:?}"
        );
    }
    Ok(())
}

#[test]
fn now_playing_keeps_its_size_in_a_window_smaller_than_usual()
-> Result<(), Box<dyn std::error::Error>> {
    let (mut runtime, _executor, _connector) = expanded_with_a_queue()?;
    let usual = drawn(&runtime, SHEET_COVER_KEY);

    runtime.set_viewport(NARROW_WINDOW, 1.0);
    settle(&mut runtime);
    let row = drawn(&runtime, &row_key(0));

    assert_eq!([usual[2], usual[3]], [400.0, 400.0]);
    assert_eq!(row[3], 56.0);
    Ok(())
}

#[test]
fn the_sheet_cover_keeps_its_shadow_and_rounded_corners() -> Result<(), Box<dyn std::error::Error>>
{
    use rune::image::encode_png_rgba8;
    use rune::tooling::{HeadlessStepper, HeadlessStepperConfig};
    use rune::{App, AppSpec, Color, Image, ImageCache, el};

    const COVER_SIZE: f32 = 100.0;
    const COVER_MARGIN: f32 = 80.0;
    const COVER_CANVAS: f32 = COVER_SIZE + COVER_MARGIN * 2.0;

    struct CoverState(Option<Image>);

    fn cover_view(state: &CoverState, _: &mut rune::Cx<CoverState>) -> rune::El {
        el().w_full()
            .h_full()
            .fill(Color::WHITE)
            .padding(COVER_MARGIN)
            .child(super::render::render_cover(
                state.0.as_ref(),
                &crate::LIGHT,
                SheetScale::usual(1.0),
            ))
    }

    let png = encode_png_rgba8(1, 1, &[20, 120, 200, 255])?;
    let Some(cover_pixels) =
        crate::cover_cache::format::decode(&ImageCache::new(Arc::new(|| {})), Arc::from(png))
    else {
        unreachable!("the test cover image decodes");
    };
    for with_cover in [false, true] {
        let cover = CoverState(with_cover.then(|| cover_pixels.clone()));
        let app = App::new(AppSpec::without_init(
            "sheet-cover-shadow",
            (COVER_CANVAS, COVER_CANVAS),
            cover_view,
        ))
        .init(move || cover);
        let config = HeadlessStepperConfig::default()
            .size(COVER_CANVAS, COVER_CANVAS)
            .scale(1.0);
        let mut stepper = HeadlessStepper::new(app, config)?;
        stepper.step_by(0.0)?;
        let frame = stepper.read_rgba_buffer()?;
        let pixel = |x: usize, y: usize| -> [u8; 4] {
            let i = (y * usize::try_from(frame.width).unwrap_or_default() + x) * 4;
            [
                frame.bytes[i],
                frame.bytes[i + 1],
                frame.bytes[i + 2],
                frame.bytes[i + 3],
            ]
        };
        let below = pixel(130, 195);
        assert!(
            below[0] < 255 && below[1] < 255 && below[2] < 255,
            "with_cover={with_cover}: expected drop shadow below cover, got {below:?}"
        );
        let corner = pixel(81, 81);
        assert!(
            corner[0] > 240 && corner[1] > 240 && corner[2] > 240,
            "with_cover={with_cover}: expected rounded top-left corner, got {corner:?}"
        );
    }
    Ok(())
}
