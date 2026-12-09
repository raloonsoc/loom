use gpui_kit as gpui;

use super::view::BAR_ID;
use gpui_kit::test::{TestEventExt, TestWindowExt};
use gpui_kit::{Entity, MouseButton, ScrollDelta, TestAppContext, point, px};

use loom_domain::PlaybackEvent;

use super::*;
use crate::app_shell::Screen;
use crate::app_shell::album_detail::track_id;
use crate::app_shell::album_grid::{NOW_PLAYING_TOGGLE_ID, card_id};
use crate::app_shell::library::LibraryContent;
use crate::app_shell::test_support::{
    FakeConnector, FakeLibrary, MemorySettings, OpenedAlbum, click, open_first_album,
    open_first_album_with, top_of,
};
use crate::app_shell::title_bar::BREADCRUMB_ROOT_ID;

const SLIDER_TRACK_ID: &str = "slider-bar-container";
const ALBUMS_UNDER_THE_BAR: usize = 24;
const EMPTY_SPOT_IN_THE_BAR: f32 = 30.0;
const WHEEL_STEP: f32 = -100.0;
pub(in crate::app_shell) const FIRST_TRACK: &str = "album-0-track-0";
const HALFWAY: f32 = 0.5;
const HALF_OF_THE_TRACK: Duration = Duration::from_secs(90);
const AFTER_THE_SEEK: Duration = Duration::from_secs(91);

pub(super) fn player_bar(opened: &OpenedAlbum, cx: &TestAppContext) -> Option<Entity<PlayerBar>> {
    cx.read(|cx| match &opened.shell.read(cx).screen {
        Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } => browser.player_bar.clone(),
        Screen::Library { .. } | Screen::Connect(_) => None,
    })
}

pub(in crate::app_shell) fn deliver(
    opened: &OpenedAlbum,
    cx: &mut TestAppContext,
    events: Vec<PlaybackEvent>,
) {
    for event in events {
        opened.connector.emit(event);
    }
    cx.executor().advance_clock(EVENT_POLL_INTERVAL);
    cx.run_until_parked();
}

pub(in crate::app_shell) fn start_first_track(
    cx: &mut TestAppContext,
) -> Option<(OpenedAlbum, Entity<PlayerBar>)> {
    start_first_track_from(cx, Arc::new(FakeConnector::default()))
}

pub(in crate::app_shell) fn start_first_track_from(
    cx: &mut TestAppContext,
    connector: Arc<FakeConnector>,
) -> Option<(OpenedAlbum, Entity<PlayerBar>)> {
    start_first_track_with(cx, connector, &Arc::default())
}

pub(in crate::app_shell) fn start_first_track_with(
    cx: &mut TestAppContext,
    connector: Arc<FakeConnector>,
    settings: &Arc<MemorySettings>,
) -> Option<(OpenedAlbum, Entity<PlayerBar>)> {
    let opened = open_first_album_with(cx, connector, settings)?;
    click(cx, opened.window, track_id(0))?;
    deliver(
        &opened,
        cx,
        vec![
            PlaybackEvent::TrackStarted(TrackId::try_from(FIRST_TRACK).ok()?),
            PlaybackEvent::StateChanged(PlaybackState::Playing),
        ],
    );
    let bar = player_bar(&opened, cx)?;
    Some((opened, bar))
}

fn position(bar: &Entity<PlayerBar>, cx: &TestAppContext) -> Duration {
    cx.read(|cx| bar.read(cx).position)
}

pub(in crate::app_shell) fn last_command(opened: &OpenedAlbum) -> Option<Command> {
    opened.connector.player.commands().pop()
}

#[gpui::test]
fn dragging_the_progress_bar_seeks_there_and_progress_continues_from_it(cx: &mut TestAppContext) {
    let started = start_first_track(cx);
    assert!(started.is_some(), "the first track starts");
    let Some((opened, bar)) = started else { return };

    let dragged = cx.update_window(opened.window, |_, window, cx| {
        window.render_frame(cx);
        let track = window.within(PROGRESS_ID).find(SLIDER_TRACK_ID).bounds();
        let target = point(track.left() + track.size.width * HALFWAY, track.center().y);
        window.pointer_down(target, MouseButton::Left, cx);
        window.pointer_up(target, MouseButton::Left, cx);
    });
    assert!(dragged.is_ok(), "the progress bar can be dragged");
    cx.run_until_parked();

    assert_eq!(
        last_command(&opened),
        Some(Command::Seek(HALF_OF_THE_TRACK))
    );
    assert_eq!(position(&bar, cx), HALF_OF_THE_TRACK);

    deliver(
        &opened,
        cx,
        vec![PlaybackEvent::Progress {
            position: AFTER_THE_SEEK,
        }],
    );

    assert_eq!(position(&bar, cx), AFTER_THE_SEEK);
}

#[gpui::test]
fn the_play_button_pauses_and_resumes_with_the_engine_state(cx: &mut TestAppContext) {
    let started = start_first_track(cx);
    assert!(started.is_some(), "the first track starts");
    let Some((opened, _bar)) = started else {
        return;
    };

    assert!(click(cx, opened.window, TOGGLE_ID).is_some());
    assert_eq!(last_command(&opened), Some(Command::Pause));

    deliver(
        &opened,
        cx,
        vec![PlaybackEvent::StateChanged(PlaybackState::Paused)],
    );
    assert!(click(cx, opened.window, TOGGLE_ID).is_some());

    assert_eq!(last_command(&opened), Some(Command::Resume));
}

#[gpui::test]
fn previous_and_next_send_their_commands(cx: &mut TestAppContext) {
    let started = start_first_track(cx);
    assert!(started.is_some(), "the first track starts");
    let Some((opened, _bar)) = started else {
        return;
    };

    assert!(click(cx, opened.window, NEXT_ID).is_some());
    assert_eq!(last_command(&opened), Some(Command::Next));
    assert!(click(cx, opened.window, PREVIOUS_ID).is_some());

    assert_eq!(last_command(&opened), Some(Command::Previous));
}

#[gpui::test]
fn shuffle_toggles_on_and_off(cx: &mut TestAppContext) {
    let started = start_first_track(cx);
    assert!(started.is_some(), "the first track starts");
    let Some((opened, _bar)) = started else {
        return;
    };

    assert!(click(cx, opened.window, SHUFFLE_ID).is_some());
    assert!(matches!(
        last_command(&opened),
        Some(Command::EnableShuffle(_))
    ));
    assert!(click(cx, opened.window, SHUFFLE_ID).is_some());

    assert_eq!(last_command(&opened), Some(Command::DisableShuffle));
}

#[gpui::test]
fn repeat_cycles_through_all_one_and_off(cx: &mut TestAppContext) {
    let started = start_first_track(cx);
    assert!(started.is_some(), "the first track starts");
    let Some((opened, _bar)) = started else {
        return;
    };

    let mut sent = Vec::new();
    for _ in 0..3 {
        assert!(click(cx, opened.window, REPEAT_ID).is_some());
        sent.extend(last_command(&opened));
    }

    assert_eq!(
        sent,
        [RepeatMode::All, RepeatMode::One, RepeatMode::Off].map(Command::SetRepeat)
    );
}

#[gpui::test]
fn the_playing_albums_card_toggles_playback(cx: &mut TestAppContext) {
    let started = start_first_track(cx);
    assert!(started.is_some(), "the first track starts");
    let Some((opened, _bar)) = started else {
        return;
    };
    assert!(click(cx, opened.window, BREADCRUMB_ROOT_ID).is_some());

    assert!(click(cx, opened.window, NOW_PLAYING_TOGGLE_ID).is_some());

    assert_eq!(last_command(&opened), Some(Command::Pause));
    assert!(
        opened.album_page(cx).is_none(),
        "the toggle does not open the album"
    );
}

#[gpui::test]
fn the_bar_is_hidden_until_a_track_starts(cx: &mut TestAppContext) {
    let opened = open_first_album(cx);
    assert!(opened.is_some(), "the album opens");
    let Some(opened) = opened else { return };
    let shown = |cx: &mut TestAppContext| {
        cx.update_window(opened.window, |_, window, cx| {
            window.render_frame(cx);
            window.try_find(BAR_ID).is_some()
        })
        .unwrap_or(false)
    };

    assert!(!shown(cx));

    let started = TrackId::try_from(FIRST_TRACK).map(PlaybackEvent::TrackStarted);
    assert!(started.is_ok(), "the track id is valid");
    click(cx, opened.window, track_id(0));
    deliver(&opened, cx, started.into_iter().collect());

    assert!(shown(cx));
}

fn back_on_a_grid_under_the_bar(cx: &mut TestAppContext) -> Option<OpenedAlbum> {
    let connector = Arc::new(FakeConnector::with_library(FakeLibrary::with_albums(
        ALBUMS_UNDER_THE_BAR,
    )));
    let (opened, _bar) = start_first_track_from(cx, connector)?;
    click(cx, opened.window, BREADCRUMB_ROOT_ID)?;
    Some(opened)
}

fn card_under_the_bar(opened: &OpenedAlbum, cx: &mut TestAppContext) -> Option<usize> {
    cx.update_window(opened.window, |_, window, _| {
        let bar = window.find(BAR_ID).bounds();
        (0..ALBUMS_UNDER_THE_BAR).find(|&index| {
            window
                .try_find(card_id(index))
                .is_some_and(|card| card.bounds().intersects(&bar))
        })
    })
    .ok()
    .flatten()
}

#[gpui::test]
fn clicking_the_bar_does_not_open_the_album_beneath(cx: &mut TestAppContext) {
    let opened = back_on_a_grid_under_the_bar(cx);
    assert!(opened.is_some(), "the grid shows under a playing bar");
    let Some(opened) = opened else { return };
    assert!(
        card_under_the_bar(&opened, cx).is_some(),
        "a card lies under the bar"
    );

    let clicked = cx.update_window(opened.window, |_, window, cx| {
        let spot = point(px(EMPTY_SPOT_IN_THE_BAR), px(EMPTY_SPOT_IN_THE_BAR));
        window.click_at(BAR_ID, spot, cx);
    });
    cx.run_until_parked();

    assert!(clicked.is_ok());
    assert!(opened.album_page(cx).is_none());
}

#[gpui::test]
fn the_wheel_over_the_bar_still_scrolls_the_grid(cx: &mut TestAppContext) {
    let opened = back_on_a_grid_under_the_bar(cx);
    assert!(opened.is_some(), "the grid shows under a playing bar");
    let Some(opened) = opened else { return };
    let before = top_of(cx, opened.window, card_id(0));

    let scrolled = cx.update_window(opened.window, |_, window, cx| {
        let step = ScrollDelta::Pixels(point(px(0.0), px(WHEEL_STEP)));
        window.scroll(BAR_ID, step, cx);
    });
    cx.run_until_parked();

    assert!(scrolled.is_ok());
    let after = top_of(cx, opened.window, card_id(0));
    assert!(after < before, "{before:?} then {after:?}");
}
