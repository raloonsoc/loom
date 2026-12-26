use std::sync::Arc;

use loom_domain::{AlbumId, PlaybackEvent, PlaybackState, Track};

use super::super::open_albums;
use super::{ALBUMS, LIST_BUTTON};
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeConnector, FakeLibrary};
use crate::shell::AlbumFilter;
use crate::shell::player_bar::EVENT_POLL_INTERVAL;
use crate::shell::test_support::{click, pump, require_fixture, settle};

const PLAYING_ALBUM: &str = "album-0";
const PLAYING_ALBUM_NAME: &str = "Album 00000";
const PLAYING_MARK_KEY: &str = "playing-mark";
const NOW_PLAYING_TOGGLE_KEY: &str = "album-card-toggle";
const PLAYING_MARK_GAP: f32 = 6.0;
const TOGGLE_SIZE: f32 = 28.0;

fn album_tracks(album: &str) -> Vec<Track> {
    let id = require_fixture(AlbumId::try_from(album).ok());
    require_fixture(FakeLibrary::tracks(&id).ok())
}

fn start_playing_album(
    runtime: &mut rune::Runtime<crate::Shell>,
    executor: &Arc<ManualExecutor>,
    connector: &FakeConnector,
    album: &str,
) {
    let tracks = album_tracks(album);
    let Some(track) = tracks.first().cloned() else {
        unreachable!("the fixture album has a track");
    };
    runtime.update(|shell, _| shell.play_tracks(tracks, 0));
    connector.emit(PlaybackEvent::TrackStarted(track.id.clone()));
    connector.emit(PlaybackEvent::StateChanged(PlaybackState::Playing));
    executor.advance(EVENT_POLL_INTERVAL);
    pump(runtime, executor);
    settle(runtime);
}

fn text_rect(runtime: &rune::Runtime<crate::Shell>, text: &str) -> Option<[f32; 4]> {
    runtime
        .elements()
        .into_iter()
        .find(|element| element.text.as_deref() == Some(text))
        .map(|element| element.rect)
}

fn element_rect(runtime: &rune::Runtime<crate::Shell>, key: &str) -> Option<[f32; 4]> {
    runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
        .map(|element| element.rect)
}

fn assert_mark_precedes_title(mark: [f32; 4], title: [f32; 4]) {
    let gap = title[0] - (mark[0] + mark[2]);
    assert!(
        (gap - PLAYING_MARK_GAP).abs() <= 0.5,
        "the playing mark sits {gap} points before the album title"
    );
}

#[test]
fn a_playing_album_card_shows_the_mark_and_toggles_playback() {
    use loom_audio::Command;

    let Some((mut runtime, executor, connector)) = open_albums(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    start_playing_album(&mut runtime, &executor, &connector, PLAYING_ALBUM);
    let mark = require_fixture(element_rect(&runtime, PLAYING_MARK_KEY));
    let title = require_fixture(text_rect(&runtime, PLAYING_ALBUM_NAME));
    assert_mark_precedes_title(mark, title);
    let (toggle, _) = require_fixture(runtime.presented(NOW_PLAYING_TOGGLE_KEY));
    assert!((toggle[2] - TOGGLE_SIZE).abs() <= 0.5);
    assert!((toggle[3] - TOGGLE_SIZE).abs() <= 0.5);
    assert_eq!(
        runtime.state.now_playing_album().map(|(_, state)| state),
        Some(PlaybackState::Playing)
    );

    let before = connector.player.commands().len();
    click(&mut runtime, NOW_PLAYING_TOGGLE_KEY);
    assert_eq!(
        connector.player.commands().get(before),
        Some(&Command::Pause)
    );
    assert!(
        runtime
            .state
            .browser()
            .is_some_and(|browser| browser.album.is_none()),
        "the toggle does not open the album"
    );

    connector.emit(PlaybackEvent::StateChanged(PlaybackState::Paused));
    executor.advance(EVENT_POLL_INTERVAL);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let before = connector.player.commands().len();
    click(&mut runtime, NOW_PLAYING_TOGGLE_KEY);
    assert_eq!(
        connector.player.commands().get(before),
        Some(&Command::Resume)
    );
    assert!(
        runtime
            .state
            .browser()
            .is_some_and(|browser| browser.album.is_none())
    );
}

#[test]
fn a_playing_album_list_row_shows_the_mark_without_a_toggle() {
    let Some((mut runtime, executor, connector)) = open_albums(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    start_playing_album(&mut runtime, &executor, &connector, PLAYING_ALBUM);
    click(&mut runtime, LIST_BUTTON);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let mark = require_fixture(element_rect(&runtime, PLAYING_MARK_KEY));
    let title = require_fixture(text_rect(&runtime, PLAYING_ALBUM_NAME));
    assert_mark_precedes_title(mark, title);
    assert!(
        runtime.presented(NOW_PLAYING_TOGGLE_KEY).is_none(),
        "the list row has no cover toggle"
    );
    click(&mut runtime, PLAYING_ALBUM);
    settle(&mut runtime);
    assert!(
        runtime
            .state
            .browser()
            .is_some_and(|browser| browser.album.is_some()),
        "the row still opens the album"
    );
}

#[test]
fn a_list_without_the_playing_album_does_not_animate_the_mark() {
    let Some((mut runtime, executor, connector)) = open_albums(FakeLibrary::with_albums(ALBUMS))
    else {
        unreachable!("the test setup is available");
    };
    runtime.window_focus(true);
    start_playing_album(&mut runtime, &executor, &connector, PLAYING_ALBUM);
    assert!(
        runtime.next_wake().is_some(),
        "the playing album card animates its mark"
    );
    runtime.update(|shell, _| {
        shell.open_album_filter(AlbumFilter::Genre("Jazz".to_owned()));
    });
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert!(
        runtime.presented(PLAYING_ALBUM).is_none(),
        "the filtered list leaves the playing album out"
    );
    assert!(
        runtime.next_wake().is_none(),
        "the absent playing album asks for no animation frames"
    );
}

#[test]
fn the_playing_mark_moves_when_another_album_starts() {
    let Some((mut runtime, executor, connector)) = open_albums(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    start_playing_album(&mut runtime, &executor, &connector, PLAYING_ALBUM);
    let first = require_fixture(element_rect(&runtime, PLAYING_MARK_KEY));
    start_playing_album(&mut runtime, &executor, &connector, "album-1");
    let second = require_fixture(element_rect(&runtime, PLAYING_MARK_KEY));
    assert_ne!(first, second, "the mark moves to the playing album");
    assert!(runtime.presented(NOW_PLAYING_TOGGLE_KEY).is_some());
}

#[test]
fn the_playing_album_mark_stops_waking_when_scrolled_offscreen() {
    let Some((mut runtime, executor, connector)) = open_albums(FakeLibrary::with_albums(40)) else {
        unreachable!("the test setup is available");
    };
    runtime.window_focus(true);
    start_playing_album(&mut runtime, &executor, &connector, PLAYING_ALBUM);
    assert!(
        runtime.next_wake().is_some(),
        "the visible playing album card animates its mark"
    );

    let scroll_key = require_fixture(
        runtime
            .state
            .browser()
            .and_then(|browser| browser.view_page(crate::shell::LibraryView::Albums))
            .map(|page| page.scroll.key().to_owned()),
    );
    runtime.update(|_, tx| tx.scroll_to_instant(scroll_key.clone(), 0.0, 2000.0));
    settle(&mut runtime);
    runtime.frame(1.0);
    assert!(
        runtime.presented(PLAYING_ALBUM).is_none(),
        "the playing album card scrolled out of view"
    );
    assert!(
        runtime.next_wake().is_none(),
        "the offscreen playing album card stops waking the view"
    );

    runtime.update(|_, tx| tx.scroll_to_instant(scroll_key.clone(), 0.0, 0.0));
    settle(&mut runtime);
    assert!(
        runtime.next_wake().is_some(),
        "the playing album card animates again when back in view"
    );

    click(&mut runtime, LIST_BUTTON);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert!(
        runtime.next_wake().is_some(),
        "the visible playing album list row animates its mark"
    );

    runtime.update(|_, tx| tx.scroll_to_instant(scroll_key.clone(), 0.0, 2000.0));
    settle(&mut runtime);
    runtime.frame(1.0);
    assert!(
        runtime.presented(PLAYING_ALBUM).is_none(),
        "the playing album list row scrolled out of view"
    );
    assert!(
        runtime.next_wake().is_none(),
        "the offscreen playing album list row stops waking the view"
    );

    runtime.update(|_, tx| tx.scroll_to_instant(scroll_key, 0.0, 0.0));
    settle(&mut runtime);
    assert!(
        runtime.next_wake().is_some(),
        "the playing album list row animates again when back in view"
    );
}
