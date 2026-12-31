use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use loom_domain::{AlbumId, MotionPreference, PlaybackEvent, PlaybackState, Settings, TrackId};
use rune::{Env, Runtime};

use super::Shell;
use super::album_page::PLAY_ID;
use super::player_bar::EVENT_POLL_INTERVAL;
use super::player_bar::{BAR_COVER_KEY, COLLAPSE_KEY, EXPAND_KEY, SHEET_COVER_KEY, SHEET_SLIDE};
use super::test_support::{albums_settings, open_library, pump, require_fixture, settle};
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeConnector, FakeLibrary};

const FIRST_FRAMES: f64 = 0.05;
const FRAME: f64 = 1.0 / 60.0;
const FIRST_FRAME_TIME: Duration = Duration::from_millis(50);
const FIRST_TRACK: &str = "album-0-track-0";
const SECOND_TRACK: &str = "album-0-track-1";
const HOME_KEY: &str = "home-recently-added-0";
const BACK_KEY: &str = "title-bar-root";
const MANY_ALBUMS: usize = 200;
const PAGE_POINT: (f32, f32) = (700.0, 400.0);
const WHEEL_DELTA: f32 = -600.0;
const SHORT_WINDOW: (f32, f32) = (1280.0, 360.0);
const TOLERANCE: f32 = 1.0;
const ALBUM_KEY: &str = "album-0";
const HEADER_COVER_KEY: &str = "album-cover";

fn handovers(runtime: &Runtime<Shell>) -> Vec<(String, String)> {
    runtime
        .matched_handovers()
        .into_iter()
        .map(|handover| (handover.from, handover.to))
        .collect()
}

fn press(runtime: &mut Runtime<Shell>, key: &str) {
    assert!(runtime.try_click(key).is_ok(), "{key} is clickable");
}

#[test]
fn a_pressed_album_cover_flies_to_the_header_and_back() {
    let (mut runtime, executor, _) =
        require_fixture(open_library(FakeLibrary::default(), albums_settings()));

    press(&mut runtime, ALBUM_KEY);

    let opened = handovers(&runtime);
    assert_eq!(opened.len(), 1, "{opened:?}");
    assert!(opened[0].0.contains(ALBUM_KEY), "{opened:?}");
    assert!(opened[0].1.contains(HEADER_COVER_KEY), "{opened:?}");
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    press(&mut runtime, BACK_KEY);

    let closed = handovers(&runtime);
    assert_eq!(closed.len(), 1, "{closed:?}");
    assert!(closed[0].0.contains(HEADER_COVER_KEY), "{closed:?}");
    assert!(closed[0].1.contains(ALBUM_KEY), "{closed:?}");
}

#[test]
fn the_cover_travels_from_the_tile_instead_of_jumping() {
    let (mut runtime, _, _) =
        require_fixture(open_library(FakeLibrary::default(), albums_settings()));
    let (tile, _) = require_fixture(runtime.presented(ALBUM_KEY));

    press(&mut runtime, ALBUM_KEY);
    runtime.frame(FIRST_FRAMES);

    let (cover, _) = require_fixture(runtime.presented(HEADER_COVER_KEY));
    settle(&mut runtime);
    let (landed, _) = require_fixture(runtime.presented(HEADER_COVER_KEY));
    assert!(cover[2] < landed[2], "{tile:?} {cover:?} {landed:?}");
}

#[test]
fn an_album_opened_without_a_cover_press_does_not_fly() {
    let (mut runtime, _, _) =
        require_fixture(open_library(FakeLibrary::default(), albums_settings()));
    let album = require_fixture(AlbumId::try_from(ALBUM_KEY).ok());

    runtime.update(|shell, _| shell.open_album(album));

    assert_eq!(handovers(&runtime), []);
}

#[test]
fn reduced_motion_keeps_the_cover_in_place() {
    let settings = Settings {
        motion: MotionPreference::Reduced,
        ..albums_settings()
    };
    let (mut runtime, _, _) = require_fixture(open_library(FakeLibrary::default(), settings));

    press(&mut runtime, ALBUM_KEY);

    assert_eq!(handovers(&runtime), []);
}

#[test]
fn a_cover_returns_to_its_tile_in_a_scrolled_grid() {
    let (mut runtime, executor, _) = require_fixture(open_library(
        FakeLibrary::with_albums(MANY_ALBUMS),
        albums_settings(),
    ));
    runtime.wheel(PAGE_POINT.0, PAGE_POINT.1, WHEEL_DELTA);
    settle(&mut runtime);
    let key = require_fixture(tile_at(&runtime, PAGE_POINT.1));
    let (tile, _) = require_fixture(runtime.presented(&key));

    press(&mut runtime, &key);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    press(&mut runtime, BACK_KEY);

    let closed = runtime.matched_handovers();
    assert_eq!(closed.len(), 1, "{closed:?}");
    assert!(closed[0].to.contains(&key), "{closed:?}");
    settle(&mut runtime);
    let (returned, _) = require_fixture(runtime.presented(&key));
    assert!(
        (returned[1] - tile[1]).abs() <= TOLERANCE,
        "{tile:?} {returned:?}"
    );
}

#[test]
fn a_cover_scrolled_out_of_the_header_does_not_fly_back() {
    let (mut runtime, executor, _) =
        require_fixture(open_library(FakeLibrary::default(), albums_settings()));
    runtime.set_viewport(SHORT_WINDOW, Env::default().scale);
    settle(&mut runtime);
    press(&mut runtime, ALBUM_KEY);
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    runtime.wheel(PAGE_POINT.0, SHORT_WINDOW.1 / 2.0, WHEEL_DELTA);
    settle(&mut runtime);
    press(&mut runtime, BACK_KEY);

    assert_eq!(handovers(&runtime), []);
}

#[test]
fn only_the_pressed_copy_of_an_album_flies_on_home() {
    let (mut runtime, executor, _) =
        require_fixture(open_library(FakeLibrary::default(), Settings::default()));
    runtime.update(|_, tx| tx.scroll_into_view(HOME_KEY.to_owned()));
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    press(&mut runtime, HOME_KEY);

    let opened = handovers(&runtime);
    assert_eq!(opened.len(), 1, "{opened:?}");
    assert!(opened[0].0.contains(HOME_KEY), "{opened:?}");
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    press(&mut runtime, BACK_KEY);

    let closed = handovers(&runtime);
    assert_eq!(closed.len(), 1, "{closed:?}");
    assert!(closed[0].1.contains(HOME_KEY), "{closed:?}");
}

fn playing() -> (Runtime<Shell>, Arc<ManualExecutor>) {
    let (runtime, executor, _) = playing_with_connector();
    (runtime, executor)
}

fn playing_with_connector() -> (Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>) {
    let (mut runtime, executor, connector) = require_fixture(open_library(
        FakeLibrary::default().with_capture_covers(),
        albums_settings(),
    ));
    press(&mut runtime, ALBUM_KEY);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    press(&mut runtime, PLAY_ID);
    let track = require_fixture(TrackId::try_from(FIRST_TRACK).ok());
    connector.emit(PlaybackEvent::TrackStarted(track));
    connector.emit(PlaybackEvent::StateChanged(PlaybackState::Paused));
    executor.advance(EVENT_POLL_INTERVAL);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    (runtime, executor, connector)
}

fn open_now_playing(runtime: &mut Runtime<Shell>, executor: &ManualExecutor, at: SystemTime) {
    runtime.set_wall_time(at);
    press(runtime, EXPAND_KEY);
    pump(runtime, executor);
    runtime.set_wall_time(at + SHEET_SLIDE);
    runtime.frame(FRAME);
    settle(runtime);
}

#[test]
fn the_player_cover_flies_into_now_playing_and_back() {
    let (mut runtime, executor) = playing();
    runtime.set_wall_time(UNIX_EPOCH);

    press(&mut runtime, EXPAND_KEY);

    let opened = handovers(&runtime);
    assert_eq!(opened.len(), 1, "{opened:?}");
    assert!(opened[0].0.contains(BAR_COVER_KEY), "{opened:?}");
    assert!(opened[0].1.contains(SHEET_COVER_KEY), "{opened:?}");
    runtime.set_wall_time(UNIX_EPOCH + SHEET_SLIDE);
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    press(&mut runtime, COLLAPSE_KEY);

    let closed = handovers(&runtime);
    assert_eq!(closed.len(), 1, "{closed:?}");
    assert!(closed[0].0.contains(SHEET_COVER_KEY), "{closed:?}");
    assert!(closed[0].1.contains(BAR_COVER_KEY), "{closed:?}");
}

#[test]
fn the_cover_still_flies_when_the_immersive_backdrop_appears_mid_flight() {
    let (mut runtime, executor) = playing();
    open_now_playing(&mut runtime, &executor, UNIX_EPOCH);
    let closed_at = UNIX_EPOCH + SHEET_SLIDE + SHEET_SLIDE;
    runtime.set_wall_time(closed_at);
    press(&mut runtime, COLLAPSE_KEY);
    executor.advance(SHEET_SLIDE);
    runtime.set_wall_time(closed_at + SHEET_SLIDE);
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    runtime.set_wall_time(closed_at + SHEET_SLIDE + SHEET_SLIDE);
    press(&mut runtime, EXPAND_KEY);
    runtime.set_wall_time(closed_at + SHEET_SLIDE + SHEET_SLIDE + FIRST_FRAME_TIME);
    runtime.frame(FIRST_FRAMES);

    let (cover, _) = require_fixture(runtime.presented(SHEET_COVER_KEY));
    settle(&mut runtime);
    let (landed, _) = require_fixture(runtime.presented(SHEET_COVER_KEY));
    assert!(cover[2] < landed[2], "{cover:?} {landed:?}");
}

#[test]
fn a_new_track_in_now_playing_does_not_fly() {
    let (mut runtime, executor, connector) = playing_with_connector();
    open_now_playing(&mut runtime, &executor, UNIX_EPOCH);
    let next = require_fixture(TrackId::try_from(SECOND_TRACK).ok());

    connector.emit(PlaybackEvent::TrackStarted(next));
    executor.advance(EVENT_POLL_INTERVAL);
    executor.run_pending();
    runtime.frame(FRAME);

    assert!(runtime.presented(SHEET_COVER_KEY).is_some());
    assert_eq!(handovers(&runtime), []);
}

fn tile_at(runtime: &Runtime<Shell>, y: f32) -> Option<String> {
    runtime
        .elements()
        .into_iter()
        .filter_map(|element| element.key.as_deref().map(str::to_owned))
        .find(|key| {
            key.starts_with("album-")
                && key.trim_start_matches("album-").parse::<usize>().is_ok()
                && runtime
                    .presented(key)
                    .is_some_and(|([_, top, _, height], _)| top <= y && y <= top + height)
        })
}

#[test]
fn the_cover_stays_in_sight_when_it_leaves_the_grid() {
    let (mut runtime, _, _) =
        require_fixture(open_library(FakeLibrary::default(), albums_settings()));
    press(&mut runtime, ALBUM_KEY);
    runtime.frame(FRAME);
    let (rect, opacity) = require_fixture(runtime.presented(HEADER_COVER_KEY));
    assert!(opacity > 0.8, "{rect:?} {opacity}");
}
