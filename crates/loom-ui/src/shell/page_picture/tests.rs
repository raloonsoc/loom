use std::sync::Arc;
use std::time::Duration;

use loom_domain::{
    AlbumId, ArtistId, ContrastPreference, PlaybackEvent, PlaybackState, Theme, TrackId,
};
use rune::{Env, Image, Runtime};

use super::{PICTURE_KEY, PREPARE_TASK, RESIZE_REST};
use crate::MusicLibrary;
use crate::background::manual::ManualExecutor;
use crate::cover_cache::COLORS_TASK;
use crate::fixtures::{FakeConnector, FakeLibrary};
use crate::page_picture::PICTURE_HEIGHT;
use crate::shell::Shell;
use crate::shell::player_bar::EVENT_POLL_INTERVAL;
use crate::shell::test_support::{
    albums_settings, open_album_page, open_library, pump, require_fixture, settle,
};

type Opened = (Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>);

const FIRST_ALBUM: &str = "album-0";
const SECOND_ALBUM: &str = "album-1";
const FIRST_TRACK: &str = "album-0-track-0";
const ARTIST: &str = "artist-0";
const PAGE_KEY: &str = "album-page";
const COVER_KEY: &str = "album-cover";
const TITLE_KEY: &str = "album-title";
const PAGE_LAYER: &str = "page-layer";
const PLAIN_TOP: f32 = 92.0;
const PAGE_POINT: (f32, f32) = (700.0, 400.0);
const WHEEL_DELTA: f32 = -120.0;
const WHEELS: usize = 6;
const HEIGHT: f32 = 900.0;
const TOLERANCE: f32 = 1.5;
const PLAYING_BAR: &str = "playing-bar-0";
const LOOKS_AT_REST: Duration = Duration::from_secs(1);
const MARK_STEP_SECONDS: f64 = 0.05;
const LARGE_SIDE: u32 = 1200;

fn open(library: FakeLibrary) -> Opened {
    require_fixture(open_album_page(library, FIRST_ALBUM))
}

fn album_picture(runtime: &Runtime<Shell>) -> Option<Image> {
    runtime.state.browser()?.album.as_ref()?.picture.image()
}

fn pixels(image: Option<Image>) -> Vec<u8> {
    let Some(frame) = image.and_then(|image| image.frame_rgba(0)) else {
        unreachable!("the page has a picture");
    };
    frame.rgba
}

fn rect(runtime: &Runtime<Shell>, key: &str) -> Option<[f32; 4]> {
    runtime
        .elements()
        .iter()
        .find(|element| element.key.as_deref() == Some(key))
        .map(|element| element.target)
}

fn place(runtime: &Runtime<Shell>, key: &str) -> Option<usize> {
    runtime
        .elements()
        .iter()
        .position(|element| element.key.as_deref() == Some(key))
}

fn assert_covers_the_top_of_the_page(runtime: &Runtime<Shell>) {
    let [left, top, width, height] = require_fixture(rect(runtime, PICTURE_KEY));
    let page = require_fixture(rect(runtime, PAGE_LAYER));
    assert!((left - page[0]).abs() < TOLERANCE, "{left} {page:?}");
    assert!((top - page[1]).abs() < TOLERANCE, "{top} {page:?}");
    assert!((width - page[2]).abs() < TOLERANCE, "{width} {page:?}");
    assert!((height - PICTURE_HEIGHT).abs() < TOLERANCE, "{height}");
}

fn top_in_the_page(runtime: &Runtime<Shell>, key: &str) -> f32 {
    let element = require_fixture(rect(runtime, key));
    let page = require_fixture(rect(runtime, PAGE_LAYER));
    element[1] - page[1]
}

fn resize(runtime: &mut Runtime<Shell>, width: f32) {
    runtime.set_viewport((width, HEIGHT), Env::default().scale);
    runtime.frame(0.0);
}

#[test]
fn an_album_has_its_cover_across_the_top_behind_the_header() {
    let (runtime, _, _) = open(FakeLibrary::default());
    assert_covers_the_top_of_the_page(&runtime);
    assert!(place(&runtime, PICTURE_KEY) < place(&runtime, TITLE_KEY));
    assert!(top_in_the_page(&runtime, TITLE_KEY) > PLAIN_TOP);
}

#[test]
fn an_artist_has_the_portrait_across_the_top() {
    let (mut runtime, executor, _) =
        require_fixture(open_library(FakeLibrary::default(), albums_settings()));
    let artist = require_fixture(ArtistId::try_from(ARTIST).ok());
    runtime.update(|shell, _| shell.open_artist(artist));
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_covers_the_top_of_the_page(&runtime);
}

#[test]
fn the_picture_scrolls_away_with_the_page() {
    let (mut runtime, _, _) = open(FakeLibrary::default().with_long_pages());
    let drawn = |runtime: &Runtime<Shell>| {
        let picture = require_fixture(place(runtime, PICTURE_KEY));
        runtime.elements()[picture].rect[1]
    };
    let before = drawn(&runtime);
    runtime.wheel(PAGE_POINT.0, PAGE_POINT.1, WHEEL_DELTA);
    settle(&mut runtime);
    let after = drawn(&runtime);
    assert!(
        (after - before - WHEEL_DELTA).abs() < TOLERANCE,
        "{before} {after}"
    );
}

#[test]
fn an_album_page_in_place_lets_the_playing_mark_move_alone() {
    let (mut runtime, executor, connector) = open(FakeLibrary::default());
    runtime.window_focus(true);
    let track = require_fixture(TrackId::try_from(FIRST_TRACK).ok());
    let album = require_fixture(AlbumId::try_from(FIRST_ALBUM).ok());
    let tracks = require_fixture(FakeLibrary::tracks(&album).ok());
    runtime.update(|shell, _| shell.play_tracks(tracks, 0));
    connector.emit(PlaybackEvent::TrackStarted(track));
    connector.emit(PlaybackEvent::StateChanged(PlaybackState::Playing));
    executor.advance(EVENT_POLL_INTERVAL);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    executor.advance(LOOKS_AT_REST);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert!(runtime.find(PLAYING_BAR).is_some());
    runtime.frame(MARK_STEP_SECONDS);
    assert_eq!(
        runtime
            .loop_step_checked_headless(MARK_STEP_SECONDS)
            .map(|_| ()),
        Ok(())
    );
}

#[test]
fn scrolling_and_playing_never_prepare_the_picture_again() {
    let (mut runtime, executor, connector) = open(FakeLibrary::default().with_long_pages());
    assert!(album_picture(&runtime).is_some());
    for _ in 0..WHEELS {
        runtime.wheel(PAGE_POINT.0, PAGE_POINT.1, WHEEL_DELTA);
        settle(&mut runtime);
        assert!(!executor.pending_named(PREPARE_TASK));
    }
    let track = require_fixture(TrackId::try_from(FIRST_TRACK).ok());
    for event in [
        PlaybackEvent::TrackStarted(track),
        PlaybackEvent::StateChanged(PlaybackState::Playing),
        PlaybackEvent::StateChanged(PlaybackState::Paused),
    ] {
        connector.emit(event);
        executor.advance(EVENT_POLL_INTERVAL);
        runtime.frame(0.0);
        assert!(!executor.pending_named(PREPARE_TASK));
    }
}

#[test]
fn another_theme_prepares_the_picture_once_more() {
    let (mut runtime, executor, _) = open(FakeLibrary::default());
    let light = pixels(album_picture(&runtime));
    runtime.update(|shell, _| shell.settings.theme = Theme::Dark);
    runtime.frame(0.0);
    assert!(executor.pending_named(PREPARE_TASK));
    executor.run_pending();
    runtime.frame(0.0);
    assert!(!executor.pending_named(PREPARE_TASK));
    assert_ne!(pixels(album_picture(&runtime)), light);
}

#[test]
fn increased_contrast_leaves_the_page_plain_until_it_is_turned_off() {
    let (mut runtime, executor, _) = open(FakeLibrary::default());
    runtime.update(|shell, _| shell.settings.contrast = ContrastPreference::Increased);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert!(album_picture(&runtime).is_none());
    assert_eq!(rect(&runtime, PICTURE_KEY), None);
    assert!((top_in_the_page(&runtime, COVER_KEY) - PLAIN_TOP).abs() < TOLERANCE);

    runtime.update(|shell, _| shell.settings.contrast = ContrastPreference::Standard);
    pump(&mut runtime, &executor);
    assert!(album_picture(&runtime).is_some());
}

#[test]
fn resizing_stretches_the_picture_and_prepares_one_at_the_end() {
    let (mut runtime, executor, _) = open(FakeLibrary::default());
    let before = pixels(album_picture(&runtime));
    for width in [1300.0, 1340.0, 1380.0, 1600.0] {
        resize(&mut runtime, width);
        executor.advance(RESIZE_REST / 2);
        runtime.frame(0.0);
        assert_eq!(pixels(album_picture(&runtime)), before);
        assert_covers_the_top_of_the_page(&runtime);
    }
    executor.advance(RESIZE_REST);
    runtime.frame(0.0);
    let after = require_fixture(album_picture(&runtime));
    let [width, height] = require_fixture(after.size());
    let page = require_fixture(rect(&runtime, PAGE_LAYER))[2];
    let rows = page / PICTURE_HEIGHT * require_fixture(u16::try_from(height).ok().map(f32::from));
    let columns = require_fixture(u16::try_from(width).ok().map(f32::from));
    assert!((columns - rows).abs() < TOLERANCE * 2.0, "{columns} {rows}");
    assert!(!executor.pending_named(PREPARE_TASK));
}

#[test]
fn a_late_picture_never_shows_in_another_album() {
    let library = || FakeLibrary::default().with_full_size_covers();
    let (expected, _, _) = require_fixture(open_album_page(library(), SECOND_ALBUM));
    let (mut runtime, executor, _) = require_fixture(open_library(library(), albums_settings()));
    executor.hold(PREPARE_TASK);
    for album in [FIRST_ALBUM, SECOND_ALBUM] {
        let album = require_fixture(AlbumId::try_from(album).ok());
        runtime.update(|shell, _| shell.open_album(album));
        pump(&mut runtime, &executor);
        assert!(album_picture(&runtime).is_none());
    }
    executor.release();
    runtime.frame(0.0);
    assert!(pixels(album_picture(&runtime)) == pixels(album_picture(&expected)));
}

#[test]
fn the_picture_ends_with_the_detail_of_the_large_cover() {
    let (runtime, _, _) = open(FakeLibrary::default().with_full_size_covers());
    let size = album_picture(&runtime).and_then(|image| image.size());
    assert_eq!(size.map(|[width, _]| width), Some(LARGE_SIDE));
}

#[test]
fn an_album_without_a_cover_keeps_its_plain_page() {
    let (mut runtime, executor, connector) = open(FakeLibrary::default());
    let id = require_fixture(AlbumId::try_from(FIRST_ALBUM).ok());
    let mut detail = require_fixture(connector.library.album(&id).ok());
    detail.album.cover_art = None;
    runtime.update(move |shell, _| {
        let page = shell
            .browser()
            .and_then(|browser| Some((browser.id, browser.album.as_ref()?.id)));
        if let Some((owner, page)) = page {
            let _ = shell.apply_album_detail(owner, page, Ok(detail));
        }
    });
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert!(album_picture(&runtime).is_none());
    assert!(rect(&runtime, PAGE_KEY).is_some());
    assert!((top_in_the_page(&runtime, TITLE_KEY) - PLAIN_TOP).abs() < TOLERANCE);
}

#[test]
fn a_picture_that_cannot_be_scheduled_leaves_the_page_working() {
    let (mut runtime, executor, _) =
        require_fixture(open_library(FakeLibrary::default(), albums_settings()));
    executor.refuse(PREPARE_TASK);
    let album = require_fixture(AlbumId::try_from(FIRST_ALBUM).ok());
    runtime.update(|shell, _| shell.open_album(album));
    pump(&mut runtime, &executor);
    assert!(album_picture(&runtime).is_none());
    assert!(rect(&runtime, TITLE_KEY).is_some());
}

#[test]
fn the_picture_waits_for_the_colors_of_the_page() {
    let (mut runtime, executor, _) =
        require_fixture(open_library(FakeLibrary::default(), albums_settings()));
    executor.hold(COLORS_TASK);
    let album = require_fixture(AlbumId::try_from(FIRST_ALBUM).ok());
    runtime.update(|shell, _| shell.open_album(album));
    pump(&mut runtime, &executor);
    assert!(executor.pending_named(COLORS_TASK));
    assert!(!executor.pending_named(PREPARE_TASK));

    executor.release();
    pump(&mut runtime, &executor);
    assert!(album_picture(&runtime).is_some());
    let page = require_fixture(runtime.state.ambience.themes())
        .page
        .palette
        .page_background;
    let picture = pixels(album_picture(&runtime));
    let last = require_fixture(picture.last_chunk::<4>());
    for (byte, channel) in last.iter().zip([page.r, page.g, page.b]) {
        assert!((f32::from(*byte) - channel * f32::from(u8::MAX)).abs() < TOLERANCE);
    }
}
