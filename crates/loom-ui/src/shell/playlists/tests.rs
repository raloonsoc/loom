use std::sync::Arc;

use loom_domain::Settings;
use rune::{Key, KeyEvent, KeyPlatform, Mods, Runtime};

use super::move_entry;
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeConnector, FakeLibrary};
use crate::shell::playlist_page::{CONFIRM_DELETE_ID, MORE_ID, TRACKS_LIST_ID};
use crate::shell::playlist_shelf::{NEW_PLAYLIST_ID, entry_id};
use crate::shell::test_support::{click, open_library, pump, require_fixture, settle};
use crate::shell::{LibraryView, Shell};

const NEW_PLAYLIST_NAME: &str = "Road trip";
const NEW_PLAYLIST: usize = 2;
const LAST_ALBUM_TRACK: usize = 4;
const SECOND_ROW: usize = 1;

type Opened = (Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>);

fn open_default() -> Opened {
    require_fixture(open_library(FakeLibrary::default(), Settings::default()))
}

fn stored_titles(connector: &FakeConnector, name: &str) -> Option<Vec<String>> {
    connector
        .library
        .stored_playlists()
        .into_iter()
        .find(|detail| detail.playlist.name == name)
        .map(|detail| detail.tracks.into_iter().map(|track| track.title).collect())
}

fn press(runtime: &mut Runtime<Shell>, key: Key) {
    runtime.key(KeyEvent {
        key,
        mods: Mods::NONE,
    });
    runtime.frame(0.0);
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

fn create_playlist(runtime: &mut Runtime<Shell>, executor: &ManualExecutor, name: &str) {
    click(runtime, NEW_PLAYLIST_ID);
    runtime.frame(0.0);
    runtime.key(KeyEvent {
        key: Key::Text(name.to_owned()),
        mods: Mods::NONE,
    });
    runtime.frame(0.0);
    press(runtime, Key::Enter);
    pump(runtime, executor);
    settle(runtime);
}

#[test]
fn editing_a_new_playlist_keeps_the_order_shown_on_screen() {
    let (mut runtime, executor, connector) = open_default();
    create_playlist(&mut runtime, &executor, NEW_PLAYLIST_NAME);
    assert_eq!(
        stored_titles(&connector, NEW_PLAYLIST_NAME),
        Some(Vec::new())
    );
    click(&mut runtime, LibraryView::Albums.entry_id());
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let (x, y) = center(&runtime, "album-0");
    runtime.secondary_down(x, y);
    runtime.secondary_up(x, y);
    settle(&mut runtime);
    assert!(runtime.find(crate::shell::action_menu::MENU_KEY).is_some());
    click(&mut runtime, "action-menu-command-3");
    click(&mut runtime, "action-menu-playlist-2");
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    click(&mut runtime, &entry_id(NEW_PLAYLIST));
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    drag_row(&mut runtime, LAST_ALBUM_TRACK, 0);
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    let (x, y) = center(&runtime, &format!("{TRACKS_LIST_ID}-{SECOND_ROW}"));
    runtime.secondary_down(x, y);
    runtime.secondary_up(x, y);
    settle(&mut runtime);
    assert!(runtime.find(crate::shell::action_menu::MENU_KEY).is_some());
    runtime.set_key_platform(KeyPlatform::Mac);
    press(&mut runtime, Key::Backspace);
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    assert_eq!(
        stored_titles(&connector, NEW_PLAYLIST_NAME),
        Some(vec![
            "Track 4".to_owned(),
            "Track 1 (Feat. Guest)".to_owned(),
            "Track 2".to_owned(),
            "Track 3".to_owned(),
        ])
    );
}

#[test]
fn deleting_a_playlist_removes_it_from_the_sidebar() {
    let (mut runtime, executor, connector) = open_default();
    create_playlist(&mut runtime, &executor, NEW_PLAYLIST_NAME);
    assert!(runtime.find(&entry_id(NEW_PLAYLIST)).is_some());

    click(&mut runtime, MORE_ID);
    settle(&mut runtime);
    press(&mut runtime, Key::Backspace);
    click(&mut runtime, CONFIRM_DELETE_ID);
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    assert_eq!(stored_titles(&connector, NEW_PLAYLIST_NAME), None);
    assert!(runtime.find(&entry_id(NEW_PLAYLIST)).is_none());
    assert!(runtime.find(&entry_id(1)).is_some());
}

#[test]
fn creating_a_playlist_opens_it_within_the_playlists_view() {
    let (mut runtime, executor, _connector) = open_default();
    create_playlist(&mut runtime, &executor, NEW_PLAYLIST_NAME);

    assert_eq!(
        runtime.state.screen_page(),
        Some(crate::shell::Page::Library(LibraryView::Playlists))
    );
    let selected = runtime.state.browser().and_then(|browser| {
        Some((
            browser.playlist_shelf.selected.clone()?,
            browser
                .playlist
                .as_ref()
                .map(|page| page.playlist.clone())?,
        ))
    });
    assert!(selected.is_some_and(|(selected, open)| selected == open));
    assert!(runtime.find(&entry_id(NEW_PLAYLIST)).is_some());
}

#[test]
fn moving_the_last_entry_to_the_top_shifts_the_rest_down() {
    let mut entries = vec!['a', 'b', 'c', 'd'];

    move_entry(&mut entries, 3, 0);

    assert_eq!(entries, vec!['d', 'a', 'b', 'c']);
}

#[test]
fn moving_an_entry_down_places_it_at_the_target_index() {
    let mut entries = vec!['a', 'b', 'c', 'd'];

    move_entry(&mut entries, 0, 2);

    assert_eq!(entries, vec!['b', 'c', 'a', 'd']);
}

#[test]
fn an_out_of_range_move_changes_nothing() {
    let mut entries = vec!['a', 'b'];

    move_entry(&mut entries, 5, 0);
    move_entry(&mut entries, 0, 5);

    assert_eq!(entries, vec!['a', 'b']);
}
