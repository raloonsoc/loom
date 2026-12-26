use std::sync::Arc;
use std::time::SystemTime;

use loom_domain::{AlbumId, CoverArtId, Favorite, PlaybackEvent, PlaybackState, Settings};
use loom_subsonic::{ErrorCode, StarTarget, SubsonicError};
use rune::{Key, KeyEvent, Mods, Runtime};

use super::{
    ALBUM_TILE_PREFIX, EMPTY_LABEL, FAILED_LABEL, FAVORITES_TASK, LOADING_LABEL, album_area,
    artist_area, summary,
};
use crate::MusicLibrary;
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeConnector, FakeLibrary, saved_server};
use crate::shell::action_menu::MENU_KEY;
use crate::shell::annotation_sync::SET_FAVORITE_TASK;
use crate::shell::library::open_session;
use crate::shell::player_bar::EVENT_POLL_INTERVAL;
use crate::shell::sidebar::LibraryView;
use crate::shell::test_support::{click, open_library, pump, require_fixture, settle};
use crate::shell::{Page, Shell};
use crate::{CoverArea, ServerConnector};

const ALBUM_COUNT: usize = 40;
const WHEEL_X: f32 = 600.0;
const WHEEL_Y: f32 = 400.0;
const WHEEL_DELTA: f32 = -150.0;
const FRAME: f64 = 1.0 / 60.0;
const SETTLE_FRAMES: f64 = 0.5;
const SERVER_STARRED_ALBUM: &str = "album-2";
const STARRED_TRACK_ALBUM: &str = "album-0";
const ALBUM_HEART_ID: &str = "album-heart";
const TRACK_HEART_ID: &str = "album-track-heart-3";
const ALBUMS_SECTION_KEY: &str = "favorites-section-albums";
const SONGS_SECTION_KEY: &str = "favorites-section-songs";

type Opened = (Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>);

fn open(library: FakeLibrary) -> Opened {
    require_fixture(open_library(library, Settings::default()))
}

fn load_favorites(runtime: &mut Runtime<Shell>, executor: &ManualExecutor) {
    click(runtime, LibraryView::Favorites.entry_id());
    pump(runtime, executor);
    settle(runtime);
}

fn open_favorites(library: FakeLibrary) -> Opened {
    let (mut runtime, executor, connector) = open(library);
    load_favorites(&mut runtime, &executor);
    (runtime, executor, connector)
}

fn counts(runtime: &Runtime<Shell>) -> Option<(usize, usize, usize)> {
    runtime.state.browser()?.favorites.counts()
}

fn has_text(runtime: &Runtime<Shell>, expected: &str) -> bool {
    runtime
        .elements()
        .into_iter()
        .any(|element| element.text.as_deref() == Some(expected))
}

fn album_tile(index: usize) -> String {
    format!("{ALBUM_TILE_PREFIX}-{index}")
}

fn press_favorite(runtime: &mut Runtime<Shell>) {
    runtime.key(KeyEvent {
        key: Key::Text("l".into()),
        mods: Mods::default(),
    });
    runtime.frame(0.0);
}

fn unstar(runtime: &mut Runtime<Shell>, executor: &ManualExecutor, key: &str) {
    let Some(([x, y, width, height], _)) = runtime.presented(key) else {
        unreachable!("the test setup is available");
    };
    runtime.secondary_down(x + width / 2.0, y + height / 2.0);
    runtime.secondary_up(x + width / 2.0, y + height / 2.0);
    settle(runtime);
    assert!(runtime.find(MENU_KEY).is_some());
    press_favorite(runtime);
    pump(runtime, executor);
    settle(runtime);
}

fn wheel(runtime: &mut Runtime<Shell>, delta: f32) {
    runtime.wheel(WHEEL_X, WHEEL_Y, delta);
    runtime.frame(FRAME);
    runtime.frame(SETTLE_FRAMES);
}

fn scroll_y(runtime: &Runtime<Shell>, key: &str) -> f64 {
    runtime.scroll_offset_f64(key).map_or(0.0, |(_, y)| y)
}

#[test]
fn summarizes_only_the_kinds_that_have_favorites() {
    assert_eq!(summary(1, 2, 0), "1 artist · 2 albums");
    assert_eq!(summary(0, 0, 1), "1 song");
    assert_eq!(summary(0, 0, 0), "");
}

#[test]
fn lists_the_starred_albums_and_tracks() {
    let (runtime, _executor, _connector) = open_favorites(FakeLibrary::default());

    assert_eq!(counts(&runtime), Some((0, 1, 1)));
    assert!(has_text(&runtime, "1 album · 1 song"));
    assert!(runtime.find(&album_tile(0)).is_some());
    assert!(runtime.find("favorite-track-0").is_some());
}

#[test]
fn removing_the_last_favorite_shows_the_empty_state() {
    let (mut runtime, executor, _connector) = open_favorites(FakeLibrary::default());
    assert_eq!(counts(&runtime), Some((0, 1, 1)));

    unstar(&mut runtime, &executor, &album_tile(0));
    assert_eq!(counts(&runtime), Some((0, 0, 1)));
    assert!(runtime.find(&album_tile(0)).is_none());
    assert!(!has_text(&runtime, EMPTY_LABEL));

    unstar(&mut runtime, &executor, "favorite-track-0");
    assert_eq!(counts(&runtime), Some((0, 0, 0)));
    assert!(runtime.find("favorite-track-0").is_none());
    assert!(has_text(&runtime, EMPTY_LABEL));
    assert!(!has_text(&runtime, FAILED_LABEL));
    assert!(!has_text(&runtime, LOADING_LABEL));
}

#[test]
fn an_album_starred_on_the_server_appears_after_reopening() {
    let (mut runtime, executor, connector) = open_favorites(FakeLibrary::default());
    let album = require_fixture(AlbumId::try_from(SERVER_STARRED_ALBUM).ok());
    connector.library.star_on_server(StarTarget::Album(album));
    click(&mut runtime, LibraryView::Albums.entry_id());
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    load_favorites(&mut runtime, &executor);

    assert_eq!(counts(&runtime), Some((0, 2, 1)));
}

#[test]
fn a_rejected_unstar_brings_the_album_back() {
    let (mut runtime, executor, _connector) = open_favorites(FakeLibrary::rejecting_favorites());
    assert_eq!(counts(&runtime), Some((0, 1, 1)));

    unstar(&mut runtime, &executor, &album_tile(0));

    assert_eq!(counts(&runtime), Some((0, 1, 1)));
    assert!(runtime.find(&album_tile(0)).is_some());
}

#[test]
fn favorites_show_loading_until_the_reply_arrives() {
    let (mut runtime, executor, _connector) = open(FakeLibrary::default());
    executor.hold(FAVORITES_TASK);
    click(&mut runtime, LibraryView::Favorites.entry_id());
    settle(&mut runtime);
    assert!(has_text(&runtime, LOADING_LABEL));
    assert_eq!(counts(&runtime), None);

    executor.release();
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(counts(&runtime), Some((0, 1, 1)));
    assert!(!has_text(&runtime, LOADING_LABEL));
}

#[test]
fn a_failed_favorites_load_shows_the_failure_state() {
    let (mut runtime, executor, _connector) = open(FakeLibrary::default());
    executor.hold(FAVORITES_TASK);
    click(&mut runtime, LibraryView::Favorites.entry_id());
    let Some((owner, request)) = runtime
        .state
        .browser()
        .map(|browser| (browser.id, browser.favorites.request))
    else {
        unreachable!("the test setup is available");
    };
    runtime.update(move |shell, _| {
        let _ = shell.finish_favorites(
            owner,
            request,
            Err(SubsonicError::Server {
                code: ErrorCode::Generic,
                message: None,
            }),
        );
    });
    settle(&mut runtime);

    assert!(has_text(&runtime, FAILED_LABEL));
    assert!(!has_text(&runtime, EMPTY_LABEL));
    assert!(!has_text(&runtime, LOADING_LABEL));
    assert_eq!(counts(&runtime), None);
}

#[test]
fn a_late_favorites_reply_after_switching_server_is_dropped() {
    let (mut runtime, executor, connector) = open_favorites(FakeLibrary::default());
    let Some((owner, request)) = runtime
        .state
        .browser()
        .map(|browser| (browser.id, browser.favorites.request))
    else {
        unreachable!("the test setup is available");
    };
    let Some(stale) = connector.library.starred().ok() else {
        unreachable!("the fixture favorites are available");
    };
    let album = require_fixture(AlbumId::try_from(SERVER_STARRED_ALBUM).ok());
    connector.library.star_on_server(StarTarget::Album(album));
    let Some(server) = saved_server().ok() else {
        unreachable!("the fixture server is available");
    };
    let Some(session) = connector.resume(server).ok() else {
        unreachable!("the fixture session is available");
    };

    runtime.update(move |shell, _| {
        open_session(
            shell,
            session,
            Page::Library(LibraryView::Favorites),
            SystemTime::now(),
        );
    });
    let first = stale.clone();
    runtime.update(move |shell, _| {
        let _ = shell.finish_favorites(owner, 0, Ok(first));
    });
    runtime.update(move |shell, _| {
        let _ = shell.finish_favorites(owner, request, Ok(stale));
    });
    settle(&mut runtime);
    assert_eq!(counts(&runtime), None);

    runtime.update(|shell, _| shell.reload_favorites());
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(counts(&runtime), Some((0, 2, 1)));
}

#[test]
fn a_late_reply_of_an_older_favorites_refresh_is_dropped() {
    let (mut runtime, executor, connector) = open_favorites(FakeLibrary::default());
    let Some((owner, request)) = runtime
        .state
        .browser()
        .map(|browser| (browser.id, browser.favorites.request))
    else {
        unreachable!("the test setup is available");
    };
    let Some(stale) = connector.library.starred().ok() else {
        unreachable!("the fixture favorites are available");
    };
    let album = require_fixture(AlbumId::try_from(SERVER_STARRED_ALBUM).ok());
    connector.library.star_on_server(StarTarget::Album(album));
    runtime.update(|shell, _| shell.reload_favorites());
    runtime.update(move |shell, _| {
        let _ = shell.finish_favorites(owner, request, Ok(stale));
    });
    settle(&mut runtime);
    assert_eq!(counts(&runtime), Some((0, 1, 1)));

    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(counts(&runtime), Some((0, 2, 1)));
}

#[test]
fn covers_use_their_own_area_and_are_forgotten_when_the_page_leaves() {
    let (mut runtime, _executor, _connector) = open_favorites(FakeLibrary::default());
    let Some(page) = runtime
        .state
        .browser()
        .and_then(|browser| browser.view_page(LibraryView::Favorites))
        .map(|page| page.id)
    else {
        unreachable!("the test setup is available");
    };
    let albums = album_area(page);
    let artists = artist_area(page);
    let cover = require_fixture(CoverArtId::try_from("cover-1").ok());
    assert_ne!(albums, artists);
    assert!(
        runtime
            .state
            .browser()
            .is_some_and(|browser| browser.covers.shows_cover(albums, &cover))
    );
    assert!(runtime.state.browser().is_some_and(|browser| {
        !browser
            .covers
            .shows(CoverArea::owned("album-grid", page.value()))
    }));

    click(&mut runtime, LibraryView::Albums.entry_id());
    settle(&mut runtime);
    assert!(runtime.state.browser().is_some_and(|browser| {
        !browser.covers.shows(albums) && !browser.covers.shows(artists)
    }));
}

#[test]
fn scroll_is_restored_on_going_back() {
    let library = FakeLibrary::with_albums(ALBUM_COUNT);
    for index in 0..ALBUM_COUNT {
        let Ok(album) = AlbumId::try_from(format!("album-{index}").as_str()) else {
            unreachable!("the fixture album id is valid");
        };
        library.star_on_server(StarTarget::Album(album));
    }
    let (mut runtime, executor, _connector) = open(library);
    load_favorites(&mut runtime, &executor);
    let Some(key) = runtime
        .state
        .browser()
        .and_then(|browser| browser.view_page(LibraryView::Favorites))
        .map(|page| page.scroll.key().to_owned())
    else {
        unreachable!("the test setup is available");
    };
    wheel(&mut runtime, WHEEL_DELTA);
    let saved = scroll_y(&runtime, &key);
    assert!(saved > 0.0, "the favorites view scrolled");

    click(&mut runtime, &album_tile(1));
    settle(&mut runtime);
    assert!(
        runtime
            .state
            .browser()
            .is_some_and(|browser| browser.album.is_some())
    );

    click(&mut runtime, "title-bar-root");
    assert!(
        runtime
            .state
            .browser()
            .is_some_and(|browser| browser.album.is_none())
    );
    assert_eq!(scroll_y(&runtime, &key), saved);
    runtime.frame(1.0);
    assert_eq!(scroll_y(&runtime, &key), saved);
}

#[test]
fn hearts_removed_on_the_album_page_leave_the_favorites_page() {
    let (mut runtime, executor, _connector) = open_favorites(FakeLibrary::default());
    assert_eq!(counts(&runtime), Some((0, 1, 1)));

    click(&mut runtime, &album_tile(0));
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    click(&mut runtime, ALBUM_HEART_ID);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    click(&mut runtime, "title-bar-root");
    settle(&mut runtime);
    assert_eq!(counts(&runtime), Some((0, 0, 1)));
    assert!(runtime.find(&album_tile(0)).is_none());

    let Some(album) = AlbumId::try_from(STARRED_TRACK_ALBUM).ok() else {
        unreachable!("the fixture album id is valid");
    };
    runtime.update(move |shell, _| shell.open_album(album));
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    click(&mut runtime, TRACK_HEART_ID);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    click(&mut runtime, "title-bar-root");
    settle(&mut runtime);

    assert_eq!(counts(&runtime), Some((0, 0, 0)));
    assert!(has_text(&runtime, EMPTY_LABEL));
}

#[test]
fn starring_from_the_album_page_shows_the_album_in_favorites() {
    let (mut runtime, executor, _connector) = open_favorites(FakeLibrary::default());
    assert_eq!(counts(&runtime), Some((0, 1, 1)));
    let Some(album) = AlbumId::try_from(SERVER_STARRED_ALBUM).ok() else {
        unreachable!("the fixture album id is valid");
    };
    runtime.update(move |shell, _| shell.open_album(album));
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    click(&mut runtime, ALBUM_HEART_ID);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    click(&mut runtime, "title-bar-root");
    settle(&mut runtime);

    assert_eq!(counts(&runtime), Some((0, 2, 1)));
    assert!(runtime.find(&album_tile(1)).is_some());
}

#[test]
fn an_accepted_star_reloads_favorites_after_a_raced_reload() {
    let (mut runtime, executor, _connector) = open_favorites(FakeLibrary::default());
    let Some(owner) = runtime.state.browser().map(|browser| browser.id) else {
        unreachable!("the test setup is available");
    };
    let Some(album) = AlbumId::try_from(SERVER_STARRED_ALBUM).ok() else {
        unreachable!("the fixture album id is valid");
    };
    let target = StarTarget::Album(album);
    executor.hold(SET_FAVORITE_TASK);
    runtime.update(move |shell, _| {
        shell.toggle_favorite(owner, &target, Favorite::Unstarred);
    });
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(counts(&runtime), Some((0, 1, 1)));

    executor.release();
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(counts(&runtime), Some((0, 2, 1)));
}

#[test]
fn a_reloaded_favorite_takes_the_server_state_over_a_settled_change() {
    let (mut runtime, executor, connector) = open_favorites(FakeLibrary::default());
    unstar(&mut runtime, &executor, &album_tile(0));
    assert_eq!(counts(&runtime), Some((0, 0, 1)));
    let Some(album) = AlbumId::try_from("album-1").ok() else {
        unreachable!("the fixture album id is valid");
    };
    connector.library.star_on_server(StarTarget::Album(album));
    runtime.update(|shell, _| shell.reload_favorites());
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(counts(&runtime), Some((0, 1, 1)));

    let Some(([x, y, width, height], _)) = runtime.presented(&album_tile(0)) else {
        unreachable!("the reloaded album is shown");
    };
    runtime.secondary_down(x + width / 2.0, y + height / 2.0);
    runtime.secondary_up(x + width / 2.0, y + height / 2.0);
    settle(&mut runtime);
    assert!(has_text(&runtime, "Remove from favorites"));
    assert!(!has_text(&runtime, "Add to favorites"));
}

#[test]
fn a_reload_does_not_bring_back_a_pending_unstar() {
    let (mut runtime, executor, _connector) = open_favorites(FakeLibrary::default());
    executor.hold(SET_FAVORITE_TASK);
    let Some(([x, y, width, height], _)) = runtime.presented(&album_tile(0)) else {
        unreachable!("the favorite album is shown");
    };
    runtime.secondary_down(x + width / 2.0, y + height / 2.0);
    runtime.secondary_up(x + width / 2.0, y + height / 2.0);
    settle(&mut runtime);
    press_favorite(&mut runtime);
    assert_eq!(counts(&runtime), Some((0, 0, 1)));

    runtime.update(|shell, _| shell.reload_favorites());
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(
        counts(&runtime),
        Some((0, 0, 1)),
        "a pending unstar stays gone"
    );

    executor.release();
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(counts(&runtime), Some((0, 0, 1)));
}

#[test]
fn favorites_sections_have_stable_keys() {
    let (mut runtime, executor, _connector) = open_favorites(FakeLibrary::default());
    assert!(runtime.find(ALBUMS_SECTION_KEY).is_some());
    assert!(runtime.find(SONGS_SECTION_KEY).is_some());

    unstar(&mut runtime, &executor, &album_tile(0));

    assert!(runtime.find(ALBUMS_SECTION_KEY).is_none());
    assert!(runtime.find(SONGS_SECTION_KEY).is_some());
}

#[test]
fn starring_reloads_favorites_once_after_the_write() {
    let (mut runtime, executor, _connector) = open_favorites(FakeLibrary::default());
    let Some((owner, before)) = runtime
        .state
        .browser()
        .map(|browser| (browser.id, browser.favorites.request))
    else {
        unreachable!("the test setup is available");
    };
    let Some(album) = AlbumId::try_from(SERVER_STARRED_ALBUM).ok() else {
        unreachable!("the fixture album id is valid");
    };
    let target = StarTarget::Album(album);
    executor.hold(SET_FAVORITE_TASK);
    runtime.update(move |shell, _| {
        shell.toggle_favorite(owner, &target, Favorite::Unstarred);
    });
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(
        runtime
            .state
            .browser()
            .map(|browser| browser.favorites.request),
        Some(before),
        "no reload before the write finishes"
    );
    assert_eq!(counts(&runtime), Some((0, 1, 1)));

    executor.release();
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(
        runtime
            .state
            .browser()
            .map(|browser| browser.favorites.request),
        Some(before + 1),
        "exactly one reload after the write"
    );
    assert_eq!(counts(&runtime), Some((0, 2, 1)));
}

#[test]
fn favorite_songs_follow_the_player_mark() {
    let (mut runtime, executor, connector) = open_favorites(FakeLibrary::default());
    click(&mut runtime, "favorite-track-0");
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let started = connector
        .player
        .commands()
        .into_iter()
        .rev()
        .find_map(|command| match command {
            loom_audio::Command::Play(queue) => queue.current().map(|track| track.id.clone()),
            _ => None,
        });
    let Some(started) = started else {
        unreachable!("the favorite row starts playback");
    };
    let deliver = |runtime: &mut Runtime<Shell>, events: Vec<PlaybackEvent>| {
        for event in events {
            connector.emit(event);
        }
        executor.advance(EVENT_POLL_INTERVAL);
        pump(runtime, &executor);
        settle(runtime);
    };
    deliver(
        &mut runtime,
        vec![
            PlaybackEvent::TrackStarted(started),
            PlaybackEvent::StateChanged(PlaybackState::Playing),
        ],
    );
    assert!(
        runtime.find("playing-mark").is_some(),
        "the favorite song is marked"
    );
    deliver(
        &mut runtime,
        vec![PlaybackEvent::StateChanged(PlaybackState::Paused)],
    );
    assert!(
        runtime.find("playing-mark").is_some(),
        "the paused favorite song stays marked"
    );
    deliver(&mut runtime, vec![PlaybackEvent::QueueFinished]);
    assert!(
        runtime.find("playing-mark").is_none(),
        "the mark clears at the end of the queue"
    );
    assert!(
        runtime.find("album-card-toggle").is_none(),
        "favorite album cards have no cover toggle"
    );
}

#[test]
fn favorite_album_cards_do_not_show_playing_marks_or_toggles() {
    let (mut runtime, executor, connector) = open_favorites(FakeLibrary::default());
    let starred = require_fixture(connector.library.starred().ok());
    let Some(album) = starred.albums.first().cloned() else {
        unreachable!("the fixture has a starred album");
    };
    let tracks = require_fixture(connector.library.album(&album.id).ok()).tracks;
    let Some(first) = tracks.first().cloned() else {
        unreachable!("the fixture album has tracks");
    };
    runtime.update(|shell, _| shell.play_tracks(tracks, 0));
    for event in [
        PlaybackEvent::TrackStarted(first.id),
        PlaybackEvent::StateChanged(PlaybackState::Playing),
    ] {
        connector.emit(event);
    }
    executor.advance(EVENT_POLL_INTERVAL);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert!(
        runtime.find("album-card-toggle").is_none(),
        "favorite album cards have no toggle"
    );
    let marks_in_tiles = runtime
        .elements()
        .into_iter()
        .filter(|element| element.key.as_deref() == Some("playing-mark"))
        .any(|element| element.path.contains(ALBUM_TILE_PREFIX));
    assert!(
        !marks_in_tiles,
        "favorite album cards do not show the playing mark"
    );
}
