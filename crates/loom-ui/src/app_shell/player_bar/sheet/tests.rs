use gpui_kit as gpui;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AnyWindowHandle, AppContext, TestAppContext, VisualTestContext, px, size};
use loom_audio::Command;
use loom_domain::{
    AudioCodec, BitDepth, DecodedFormat, Hertz, PlaybackEvent, PlaybackState, TrackId,
};

use super::*;
use crate::app_shell::player_bar::format_badge::FORMAT_BADGE_ID;
use crate::app_shell::player_bar::tests::{FIRST_TRACK, deliver, last_command, start_first_track};
use crate::app_shell::player_bar::up_next::up_next_row;
use crate::app_shell::player_bar::view::BAR_ID;
use crate::app_shell::player_bar::{EXPAND_ID, TOGGLE_ID};
use crate::app_shell::test_support::{FIRST_ALBUM_TITLE, OpenedAlbum, bounds_of, click, top_of};
use crate::app_shell::title_bar::{BREADCRUMB_ROOT_ID, Breadcrumb};

const SHUFFLED: [&str; 3] = ["album-0-track-3", "album-0-track-1", "album-0-track-4"];
const AFTER_THE_JUMP: [&str; 2] = ["album-0-track-1", "album-0-track-4"];
const SECOND_TRACK: &str = "album-0-track-1";
const NARROW_WINDOW_WIDTH: f32 = 960.0;
const NARROW_WINDOW_HEIGHT: f32 = 800.0;

fn start_second_track(opened: &OpenedAlbum, cx: &mut TestAppContext) {
    let started = TrackId::try_from(SECOND_TRACK).map(PlaybackEvent::TrackStarted);
    deliver(opened, cx, started.into_iter().collect());
}

fn shows(cx: &mut TestAppContext, window: AnyWindowHandle, id: &'static str) -> bool {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.try_find(id).is_some()
    })
    .unwrap_or(false)
}

fn queue_changed(ids: &[&str]) -> Option<PlaybackEvent> {
    let upcoming = ids
        .iter()
        .map(|&id| TrackId::try_from(id).ok())
        .collect::<Option<Vec<_>>>()?;
    Some(PlaybackEvent::QueueChanged {
        played: Vec::new(),
        upcoming,
    })
}

fn jump_to(id: &str) -> Option<Command> {
    TrackId::try_from(id).ok().map(Command::JumpTo)
}

fn expanded(cx: &mut TestAppContext) -> Option<OpenedAlbum> {
    let (opened, _bar) = start_first_track(cx)?;
    click(cx, opened.window, EXPAND_ID)?;
    cx.update_window(opened.window, |_, window, cx| window.render_frame(cx))
        .ok()?;
    cx.executor().advance_clock(SHEET_SLIDE);
    cx.run_until_parked();
    Some(opened)
}

fn breadcrumb(opened: &OpenedAlbum, cx: &mut TestAppContext) -> Option<Breadcrumb> {
    cx.update(|cx| opened.shell.update(cx, |shell, cx| shell.breadcrumb(cx)))
}

#[gpui::test]
fn the_expand_button_opens_the_sheet_and_hides_the_bar(cx: &mut TestAppContext) {
    let opened = expanded(cx);
    assert!(opened.is_some(), "the sheet opens");
    let Some(opened) = opened else { return };

    assert!(shows(cx, opened.window, SHEET_ID));
    assert!(!shows(cx, opened.window, BAR_ID));
    assert_eq!(
        breadcrumb(&opened, cx).and_then(|breadcrumb| breadcrumb.leaf),
        Some(NOW_PLAYING_LABEL.into())
    );
}

#[gpui::test]
fn the_sheet_shows_the_format_the_engine_decodes(cx: &mut TestAppContext) {
    let opened = expanded(cx);
    assert!(opened.is_some(), "the sheet opens");
    let Some(opened) = opened else { return };
    assert!(
        !shows(cx, opened.window, FORMAT_BADGE_ID),
        "nothing is known about the format yet"
    );

    let decoded = DecodedFormat {
        codec: Some(AudioCodec::Flac),
        sample_rate: Hertz::try_from(44_100).ok(),
        bit_depth: BitDepth::try_from(16).ok(),
    };
    let reported = TrackId::try_from(FIRST_TRACK).map(|track| PlaybackEvent::StreamFormat {
        track,
        format: decoded,
    });
    deliver(&opened, cx, reported.into_iter().collect());

    assert!(shows(cx, opened.window, FORMAT_BADGE_ID));
}

#[gpui::test]
fn up_next_follows_the_engine_queue_order(cx: &mut TestAppContext) {
    let opened = expanded(cx);
    assert!(opened.is_some(), "the sheet opens");
    let Some(opened) = opened else { return };

    deliver(&opened, cx, queue_changed(&SHUFFLED).into_iter().collect());
    assert!(click(cx, opened.window, up_next_row(0)).is_some());
    assert_eq!(last_command(&opened), jump_to(SHUFFLED[0]));

    let started = TrackId::try_from(SHUFFLED[0]).map(PlaybackEvent::TrackStarted);
    deliver(
        &opened,
        cx,
        started
            .into_iter()
            .chain(queue_changed(&AFTER_THE_JUMP))
            .collect(),
    );
    assert!(click(cx, opened.window, up_next_row(0)).is_some());

    assert_eq!(last_command(&opened), jump_to(AFTER_THE_JUMP[0]));
}

#[gpui::test]
fn the_sheet_play_button_toggles_playback(cx: &mut TestAppContext) {
    let opened = expanded(cx);
    assert!(opened.is_some(), "the sheet opens");
    let Some(opened) = opened else { return };

    assert!(click(cx, opened.window, TOGGLE_ID).is_some());

    assert_eq!(last_command(&opened), Some(Command::Pause));
}

#[gpui::test]
fn the_collapse_button_slides_the_sheet_away_and_shows_the_bar(cx: &mut TestAppContext) {
    let opened = expanded(cx);
    assert!(opened.is_some(), "the sheet opens");
    let Some(opened) = opened else { return };

    assert!(click(cx, opened.window, COLLAPSE_ID).is_some());
    cx.executor().advance_clock(SHEET_SLIDE);
    cx.run_until_parked();

    assert!(!shows(cx, opened.window, SHEET_ID));
    assert!(shows(cx, opened.window, BAR_ID));
    assert_eq!(
        breadcrumb(&opened, cx).and_then(|breadcrumb| breadcrumb.leaf),
        Some(FIRST_ALBUM_TITLE.into())
    );
}

#[gpui::test]
fn the_breadcrumb_root_collapses_the_sheet(cx: &mut TestAppContext) {
    let opened = expanded(cx);
    assert!(opened.is_some(), "the sheet opens");
    let Some(opened) = opened else { return };

    assert!(click(cx, opened.window, BREADCRUMB_ROOT_ID).is_some());
    cx.executor().advance_clock(SHEET_SLIDE);
    cx.run_until_parked();

    assert!(!shows(cx, opened.window, SHEET_ID));
}

#[gpui::test]
fn finishing_the_queue_closes_the_sheet(cx: &mut TestAppContext) {
    let opened = expanded(cx);
    assert!(opened.is_some(), "the sheet opens");
    let Some(opened) = opened else { return };

    deliver(
        &opened,
        cx,
        vec![
            PlaybackEvent::QueueFinished,
            PlaybackEvent::StateChanged(PlaybackState::Stopped),
        ],
    );

    assert!(!shows(cx, opened.window, SHEET_ID));
}

#[gpui::test]
fn the_next_track_rises_into_place(cx: &mut TestAppContext) {
    let opened = expanded(cx);
    assert!(opened.is_some(), "the sheet opens");
    let Some(opened) = opened else { return };
    cx.executor().advance_clock(TRACK_REVEAL);
    let settled = top_of(cx, opened.window, TRACK_REVEAL_ID);

    start_second_track(&opened, cx);
    let entering = top_of(cx, opened.window, TRACK_REVEAL_ID);
    cx.executor().advance_clock(TRACK_REVEAL);
    cx.run_until_parked();

    assert!(entering > settled, "{entering:?} starts below {settled:?}");
    assert_eq!(top_of(cx, opened.window, TRACK_REVEAL_ID), settled);
}

#[gpui::test]
fn with_reduced_motion_the_next_track_is_in_place_at_once(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let opened = expanded(cx);
    assert!(opened.is_some(), "the sheet opens");
    let Some(opened) = opened else { return };
    let settled = top_of(cx, opened.window, TRACK_REVEAL_ID);

    start_second_track(&opened, cx);

    assert!(settled.is_some());
    assert_eq!(top_of(cx, opened.window, TRACK_REVEAL_ID), settled);
}

#[gpui::test]
fn the_sheet_title_stays_inside_a_narrow_playing_column(cx: &mut TestAppContext) {
    let opened = expanded(cx);
    assert!(opened.is_some(), "the sheet opens");
    let Some(opened) = opened else { return };
    VisualTestContext::from_window(opened.window, cx)
        .simulate_resize(size(px(NARROW_WINDOW_WIDTH), px(NARROW_WINDOW_HEIGHT)));
    cx.run_until_parked();
    bounds_of(cx, opened.window, SHEET_TITLE_MARQUEE_ID);

    let column = bounds_of(cx, opened.window, PLAYING_COLUMN_ID);
    let titles = [SHEET_TITLE_MARQUEE_ID, SHEET_SUBTITLE_MARQUEE_ID]
        .map(|id| bounds_of(cx, opened.window, id));

    assert!(column.is_some(), "the playing column shows");
    let Some(column) = column else { return };
    for title in titles {
        assert!(
            title.is_some_and(|title| title.right() <= column.right()),
            "{title:?} overflows {column:?}"
        );
    }
}
