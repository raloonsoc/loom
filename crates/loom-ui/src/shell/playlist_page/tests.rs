mod areas;
mod cover;
mod editing;
mod look;
mod menu;
mod playing;
mod sort;

use loom_audio::Command;
use loom_domain::{PlaylistId, Settings, TrackId};
use rune::{Key, KeyEvent, KeyPlatform, Mods, Runtime};
use std::sync::Arc;

use super::{LOAD_TASK, TRACKS_LIST_ID};
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeConnector, FakeLibrary};
use crate::shell::Shell;
use crate::shell::library::Browser;
use crate::shell::playlist_shelf::entry_id;
use crate::shell::sidebar::LibraryView;
use crate::shell::test_support::{click, open_library, pump, require_fixture, settle};

const LONG_PLAYLIST: usize = 0;
const SHORT_PLAYLIST: usize = 1;
const FIFTH_TRACK: usize = 4;
const LONG_PLAYLIST_TRACKS: usize = 300;

type Opened = (Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>);

fn open_default() -> Opened {
    require_fixture(open_library(FakeLibrary::default(), Settings::default()))
}

fn open_unread() -> Opened {
    let library = FakeLibrary::default().with_playlist_covers();
    require_fixture(open_library(library, Settings::default()))
}

fn open_page(runtime: &mut Runtime<Shell>, executor: &ManualExecutor, position: usize) {
    click(runtime, &entry_id(position));
    pump(runtime, executor);
    settle(runtime);
}

fn browser(runtime: &Runtime<Shell>) -> Option<&Browser> {
    runtime.state.browser()
}

fn page_ids(runtime: &Runtime<Shell>) -> Option<Vec<TrackId>> {
    browser(runtime)?.playlist.as_ref().map(|page| {
        page.tracks
            .tracks()
            .iter()
            .map(|track| track.id.clone())
            .collect()
    })
}

fn page_titles(runtime: &Runtime<Shell>) -> Option<Vec<String>> {
    browser(runtime)?.playlist.as_ref().map(|page| {
        page.tracks
            .tracks()
            .iter()
            .map(|track| track.title.clone())
            .collect()
    })
}

fn stored_titles(connector: &FakeConnector, name: &str) -> Option<Vec<String>> {
    connector
        .library
        .stored_playlists()
        .into_iter()
        .find(|detail| detail.playlist.name == name)
        .map(|detail| detail.tracks.into_iter().map(|track| track.title).collect())
}

fn stored_ids(connector: &FakeConnector, playlist: &PlaylistId) -> Option<Vec<TrackId>> {
    connector
        .library
        .stored_playlists()
        .into_iter()
        .find(|detail| detail.playlist.id == *playlist)
        .map(|detail| detail.tracks.into_iter().map(|track| track.id).collect())
}

fn center(runtime: &Runtime<Shell>, key: &str) -> (f32, f32) {
    let ([x, y, w, h], _) = require_fixture(runtime.presented(key));
    (x + w * 0.5, y + h * 0.5)
}

fn drag_row(runtime: &mut Runtime<Shell>, from: usize, to: usize) {
    let (from_x, from_y) = center(runtime, &format!("{TRACKS_LIST_ID}-{from}"));
    let (to_x, to_y) = center(runtime, &format!("{TRACKS_LIST_ID}-{to}"));
    runtime.pointer_move(from_x, from_y);
    runtime.pointer_down(from_x, from_y);
    runtime.pointer_move(from_x, from_y + 10.0);
    assert!(
        runtime.active_app_drag().is_some(),
        "the row started a payload drag"
    );
    runtime.pointer_move(to_x, to_y);
    runtime.frame(0.0);
    runtime.pointer_up(to_x, to_y);
    settle(runtime);
}

fn press(runtime: &mut Runtime<Shell>, key: Key) {
    runtime.key(KeyEvent {
        key,
        mods: Mods::NONE,
    });
    runtime.frame(0.0);
}

#[test]
fn the_sidebar_lists_the_server_playlists() {
    let (runtime, _executor, _connector) = open_default();
    let names: Vec<String> = if let Some(browser) = browser(&runtime) {
        browser
            .playlists
            .entries
            .iter()
            .map(|playlist| playlist.name.clone())
            .collect()
    } else {
        Vec::new()
    };
    assert_eq!(
        names,
        vec!["Playlist 0".to_owned(), "Playlist 1".to_owned()]
    );
    assert!(runtime.find(&entry_id(0)).is_some());
    assert!(runtime.find(&entry_id(1)).is_some());
}

#[test]
fn a_long_playlist_shows_every_track_in_server_order() {
    let (mut runtime, executor, _connector) = open_default();
    open_page(&mut runtime, &executor, LONG_PLAYLIST);

    let ids = page_ids(&runtime).unwrap_or_default();
    let expected = (0..LONG_PLAYLIST_TRACKS)
        .map(|number| TrackId::try_from(format!("playlist-{LONG_PLAYLIST}-track-{number}")))
        .collect::<Result<Vec<_>, _>>()
        .unwrap_or_default();

    assert_eq!(ids, expected);
    assert!(runtime.find(&format!("{TRACKS_LIST_ID}-0")).is_some());
    assert!(
        runtime
            .find(&format!("{TRACKS_LIST_ID}-{}", LONG_PLAYLIST_TRACKS - 1))
            .is_none(),
        "only visible rows are rendered"
    );
}

#[test]
fn playing_the_fifth_track_continues_with_the_sixth() {
    let (mut runtime, executor, connector) = open_default();
    open_page(&mut runtime, &executor, LONG_PLAYLIST);

    click(&mut runtime, &format!("{TRACKS_LIST_ID}-{FIFTH_TRACK}"));

    let queue = connector
        .player
        .commands()
        .into_iter()
        .find_map(|command| match command {
            Command::Play(queue) => Some(queue),
            _ => None,
        });
    let titles = queue.map(|queue| {
        (
            queue.current().map(|track| track.title.clone()),
            queue.upcoming().next().map(|track| track.title.clone()),
        )
    });
    assert_eq!(
        titles,
        Some((Some("Song 4".to_owned()), Some("Song 5".to_owned())))
    );
}

#[test]
fn the_open_playlist_is_highlighted_until_another_view_opens() {
    let (mut runtime, executor, _connector) = open_default();
    open_page(&mut runtime, &executor, LONG_PLAYLIST);
    let selected = |runtime: &Runtime<Shell>| {
        browser(runtime).and_then(|browser| browser.playlist_shelf.selected.clone())
    };
    assert_eq!(
        selected(&runtime).map(|id| id.to_string()),
        Some(format!("playlist-{LONG_PLAYLIST}"))
    );

    click(&mut runtime, LibraryView::Albums.entry_id());

    assert_eq!(selected(&runtime), None);
    assert!(browser(&runtime).is_some_and(|browser| browser.playlist.is_none()));
}

#[test]
fn the_breadcrumb_shows_the_playlist_name_when_it_arrives() {
    let (mut runtime, executor, _connector) = open_unread();
    executor.hold(LOAD_TASK);
    click(&mut runtime, &entry_id(SHORT_PLAYLIST));
    pump(&mut runtime, &executor);

    assert_eq!(
        browser(&runtime)
            .and_then(|browser| browser.playlist.as_ref())
            .and_then(|page| page.title.clone()),
        None
    );
    assert_eq!(
        runtime.state.breadcrumb().and_then(|crumb| crumb.leaf),
        None
    );

    executor.release();
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    assert_eq!(
        browser(&runtime)
            .and_then(|browser| browser.playlist.as_ref())
            .and_then(|page| page.title.clone()),
        Some("Playlist 1".to_owned())
    );
    assert_eq!(
        runtime.state.breadcrumb().and_then(|crumb| crumb.leaf),
        Some("Playlist 1".to_owned())
    );
}

#[test]
fn a_playlist_page_keeps_its_scroll_offset_across_a_refresh() {
    let (mut runtime, executor, _connector) = open_default();
    open_page(&mut runtime, &executor, LONG_PLAYLIST);
    let (page_id, key) = require_fixture(browser(&runtime).and_then(|browser| {
        let page = browser.playlist.as_ref()?;
        Some((page.id, page.scroll.key().to_owned()))
    }));
    assert_eq!(key, format!("page-scroll-{}", page_id.value()));

    runtime.wheel(600.0, 400.0, -160.0);
    runtime.frame(1.0 / 60.0);
    runtime.frame(0.5);
    let saved = runtime.scroll_offset_f64(&key).map_or(0.0, |(_, y)| y);
    assert!(saved > 0.0, "the playlist page scrolled");

    runtime.set_key_platform(KeyPlatform::Mac);
    runtime.key(KeyEvent {
        key: Key::Function(5),
        mods: Mods::default(),
    });
    runtime.frame(0.0);
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    assert_eq!(
        browser(&runtime)
            .and_then(|browser| browser.playlist.as_ref())
            .map(|page| page.id),
        Some(page_id)
    );
    assert_eq!(
        runtime.scroll_offset_f64(&key).map_or(0.0, |(_, y)| y),
        saved
    );
}

#[test]
fn the_more_button_on_a_playlist_row_removes_that_entry() {
    let (mut runtime, executor, connector) = open_default();
    open_page(&mut runtime, &executor, SHORT_PLAYLIST);
    let ([x, y, w, h], _) = require_fixture(runtime.presented("playlist-track-1"));
    let (click_x, click_y) = (x + w - 30.0, y + h * 0.5);
    runtime.pointer_move(click_x, click_y);
    runtime.frame(0.0);
    runtime.pointer_down(click_x, click_y);
    runtime.pointer_up(click_x, click_y);
    settle(&mut runtime);
    assert!(runtime.find(crate::shell::action_menu::MENU_KEY).is_some());

    runtime.set_key_platform(KeyPlatform::Mac);
    press(&mut runtime, Key::Backspace);
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    let playlist = require_fixture(PlaylistId::try_from("playlist-1").ok());
    assert_eq!(
        stored_ids(&connector, &playlist),
        Some(vec![
            require_fixture(TrackId::try_from("playlist-1-track-0").ok()),
            require_fixture(TrackId::try_from("playlist-1-track-2").ok()),
        ])
    );
}
