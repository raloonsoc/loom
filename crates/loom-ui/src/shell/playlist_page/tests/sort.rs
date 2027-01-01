use std::sync::Arc;

use loom_audio::Command;
use loom_domain::{PlaybackQueue, PlaylistId, PlaylistSort, Settings, TrackId};
use loom_subsonic::PlaylistChanges;
use rune::{Key, KeyPlatform, Runtime};

use super::super::cover::COVER_AREA;
use super::super::{CONFIRM_DELETE_ID, MORE_ID, PLAY_ID, SHUFFLE_ID, TRACKS_LIST_ID};
use super::{
    LONG_PLAYLIST, SHORT_PLAYLIST, center, drag_row, open_default, open_page, page_ids,
    page_titles, press, stored_ids,
};
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeConnector, FakeLibrary};
use crate::shell::playlist_mosaic::mosaic_covers;
use crate::shell::test_support::{
    click, library_runtime, open_library, pump, require_fixture, settle,
};
use crate::shell::{LIBRARY_REFRESH_INTERVAL, Shell};
use crate::{CoverArea, MusicLibrary, PlaylistSorts, ServerConnector};

const SORT_BUTTON: &str = "playlist-sort";
const SORT_MENU: &str = "playlist-sort-menu";
const PLAYLIST_ORDER: &str = "playlist-sort-option-0";
const NEWEST_FIRST: &str = "playlist-sort-option-1";

fn short_playlist() -> PlaylistId {
    require_fixture(PlaylistId::try_from("playlist-1").ok())
}

fn track(id: &str) -> TrackId {
    require_fixture(TrackId::try_from(id).ok())
}

fn songs(numbers: &[usize]) -> Vec<TrackId> {
    numbers
        .iter()
        .map(|number| track(&format!("playlist-1-track-{number}")))
        .collect()
}

fn choose(runtime: &mut Runtime<Shell>, executor: &ManualExecutor, option: &str) {
    click(runtime, SORT_BUTTON);
    settle(runtime);
    click(runtime, option);
    pump(runtime, executor);
    settle(runtime);
}

fn add_elsewhere(connector: &FakeConnector, added: TrackId) {
    let edited = connector.library.update_playlist(
        &short_playlist(),
        &PlaylistChanges {
            added: vec![added],
            ..PlaylistChanges::default()
        },
    );
    assert!(edited.is_ok(), "the server applies the edit");
}

fn refresh(runtime: &mut Runtime<Shell>, executor: &ManualExecutor) {
    executor.advance(LIBRARY_REFRESH_INTERVAL);
    runtime.frame(0.0);
    pump(runtime, executor);
    settle(runtime);
}

fn open_song_menu(runtime: &mut Runtime<Shell>, row: usize) {
    let (x, y) = center(runtime, &format!("{TRACKS_LIST_ID}-{row}"));
    runtime.secondary_down(x, y);
    runtime.secondary_up(x, y);
    settle(runtime);
    assert!(runtime.find(crate::shell::action_menu::MENU_KEY).is_some());
}

fn remove_from_menu(runtime: &mut Runtime<Shell>, executor: &ManualExecutor) {
    runtime.set_key_platform(KeyPlatform::Mac);
    press(runtime, Key::Backspace);
    pump(runtime, executor);
    settle(runtime);
}

fn last_played(connector: &FakeConnector) -> PlaybackQueue {
    require_fixture(connector.player.commands().into_iter().rev().find_map(
        |command| match command {
            Command::Play(queue) => Some(queue),
            _ => None,
        },
    ))
}

fn saved(connector: &FakeConnector) -> PlaylistSort {
    require_fixture(connector.playlist_sorts.load(&short_playlist()).ok())
}

#[test]
fn newest_first_puts_the_last_song_at_the_top() {
    let (mut runtime, executor, connector) = open_default();
    open_page(&mut runtime, &executor, SHORT_PLAYLIST);
    assert_eq!(page_ids(&runtime), Some(songs(&[0, 1, 2])));

    choose(&mut runtime, &executor, NEWEST_FIRST);
    assert_eq!(page_ids(&runtime), Some(songs(&[2, 1, 0])));
    assert!(runtime.presented(SORT_MENU).is_none());
    assert_eq!(
        stored_ids(&connector, &short_playlist()),
        Some(songs(&[0, 1, 2])),
        "the server keeps its order"
    );

    choose(&mut runtime, &executor, PLAYLIST_ORDER);
    assert_eq!(page_ids(&runtime), Some(songs(&[0, 1, 2])));
}

#[test]
fn the_keyboard_chooses_the_order_and_closes_the_menu() {
    let (mut runtime, executor, _connector) = open_default();
    open_page(&mut runtime, &executor, SHORT_PLAYLIST);

    click(&mut runtime, SORT_BUTTON);
    press(&mut runtime, Key::Escape);
    assert!(runtime.presented(SORT_MENU).is_none());
    assert_eq!(page_ids(&runtime), Some(songs(&[0, 1, 2])));

    click(&mut runtime, SORT_BUTTON);
    press(&mut runtime, Key::Down);
    press(&mut runtime, Key::Enter);
    assert!(runtime.presented(SORT_MENU).is_none());
    assert_eq!(page_ids(&runtime), Some(songs(&[2, 1, 0])));
}

#[test]
fn playing_follows_the_order_on_screen() {
    let (mut runtime, executor, connector) = open_default();
    open_page(&mut runtime, &executor, SHORT_PLAYLIST);
    choose(&mut runtime, &executor, NEWEST_FIRST);

    click(&mut runtime, PLAY_ID);
    pump(&mut runtime, &executor);
    let played = last_played(&connector);
    let order: Vec<TrackId> = played
        .current()
        .into_iter()
        .chain(played.upcoming())
        .map(|track| track.id.clone())
        .collect();
    assert_eq!(order, songs(&[2, 1, 0]));

    click(&mut runtime, &format!("{TRACKS_LIST_ID}-1"));
    pump(&mut runtime, &executor);
    let played = last_played(&connector);
    assert_eq!(
        played.current().map(|track| track.id.clone()),
        Some(track("playlist-1-track-1"))
    );
    assert_eq!(
        played.upcoming().next().map(|track| track.id.clone()),
        Some(track("playlist-1-track-0"))
    );

    click(&mut runtime, SHUFFLE_ID);
    pump(&mut runtime, &executor);
    assert_eq!(last_played(&connector).upcoming().count(), 2);
}

#[test]
fn removing_a_song_from_newest_first_removes_that_copy_and_no_other() {
    let (mut runtime, executor, connector) = open_default();
    add_elsewhere(&connector, track("playlist-1-track-1"));
    open_page(&mut runtime, &executor, SHORT_PLAYLIST);
    choose(&mut runtime, &executor, NEWEST_FIRST);
    assert_eq!(page_ids(&runtime), Some(songs(&[1, 2, 1, 0])));

    open_song_menu(&mut runtime, 0);
    remove_from_menu(&mut runtime, &executor);
    assert_eq!(
        stored_ids(&connector, &short_playlist()),
        Some(songs(&[0, 1, 2]))
    );
    assert_eq!(page_ids(&runtime), Some(songs(&[2, 1, 0])));
    assert_eq!(
        page_titles(&runtime),
        Some(vec![
            "Song 2".to_owned(),
            "Song 1".to_owned(),
            "Song 0".to_owned(),
        ])
    );

    open_song_menu(&mut runtime, 2);
    remove_from_menu(&mut runtime, &executor);
    assert_eq!(
        stored_ids(&connector, &short_playlist()),
        Some(songs(&[1, 2]))
    );
}

#[test]
fn the_same_song_at_both_ends_is_removed_from_the_chosen_end() {
    let (mut runtime, executor, connector) = open_default();
    let (ends, middle) = (track("album-0-track-1"), track("album-0-track-2"));
    let edited = connector.library.update_playlist(
        &short_playlist(),
        &PlaylistChanges {
            removed: vec![0, 1, 2],
            added: vec![ends.clone(), middle.clone(), ends.clone()],
            ..PlaylistChanges::default()
        },
    );
    assert!(edited.is_ok(), "the server applies the edit");
    open_page(&mut runtime, &executor, SHORT_PLAYLIST);
    assert_eq!(
        page_ids(&runtime),
        Some(vec![ends.clone(), middle.clone(), ends.clone()])
    );
    choose(&mut runtime, &executor, NEWEST_FIRST);

    open_song_menu(&mut runtime, 0);
    remove_from_menu(&mut runtime, &executor);

    assert_eq!(
        stored_ids(&connector, &short_playlist()),
        Some(vec![ends, middle])
    );
}

#[test]
fn a_song_added_while_the_menu_is_open_does_not_change_which_one_is_removed() {
    let (mut runtime, executor, connector) = open_default();
    open_page(&mut runtime, &executor, SHORT_PLAYLIST);
    choose(&mut runtime, &executor, NEWEST_FIRST);
    open_song_menu(&mut runtime, 0);

    let added = track("album-0-track-2");
    add_elsewhere(&connector, added.clone());
    refresh(&mut runtime, &executor);
    assert_eq!(
        page_ids(&runtime).and_then(|ids| ids.first().cloned()),
        Some(added.clone())
    );
    remove_from_menu(&mut runtime, &executor);

    let mut left = songs(&[0, 1]);
    left.push(added);
    assert_eq!(stored_ids(&connector, &short_playlist()), Some(left));
}

#[test]
fn a_song_another_client_adds_appears_first() {
    let (mut runtime, executor, connector) = open_default();
    open_page(&mut runtime, &executor, SHORT_PLAYLIST);
    choose(&mut runtime, &executor, NEWEST_FIRST);

    let added = track("album-0-track-2");
    add_elsewhere(&connector, added.clone());
    refresh(&mut runtime, &executor);

    let mut expected = vec![added];
    expected.extend(songs(&[2, 1, 0]));
    assert_eq!(page_ids(&runtime), Some(expected));
}

#[test]
fn songs_are_only_moved_in_the_order_of_the_playlist() {
    let (mut runtime, executor, connector) = open_default();
    open_page(&mut runtime, &executor, SHORT_PLAYLIST);
    choose(&mut runtime, &executor, NEWEST_FIRST);

    let (x, y) = center(&runtime, &format!("{TRACKS_LIST_ID}-2"));
    runtime.pointer_move(x, y);
    runtime.pointer_down(x, y);
    runtime.pointer_move(x, y - 10.0);
    assert!(runtime.active_app_drag().is_none());
    runtime.pointer_up(x, y - 10.0);
    settle(&mut runtime);

    choose(&mut runtime, &executor, PLAYLIST_ORDER);
    drag_row(&mut runtime, 2, 0);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(
        stored_ids(&connector, &short_playlist()),
        Some(songs(&[2, 0, 1]))
    );
}

#[test]
fn each_playlist_remembers_its_own_order_after_closing_loom() {
    let (mut runtime, executor, connector) = open_default();
    open_page(&mut runtime, &executor, SHORT_PLAYLIST);
    choose(&mut runtime, &executor, NEWEST_FIRST);
    open_page(&mut runtime, &executor, LONG_PLAYLIST);
    assert_eq!(
        page_ids(&runtime).and_then(|ids| ids.first().cloned()),
        Some(track("playlist-0-track-0"))
    );
    drop(runtime);

    let connection: Arc<dyn ServerConnector> = connector;
    let (mut runtime, executor) = require_fixture(library_runtime(connection, Settings::default()));
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    open_page(&mut runtime, &executor, SHORT_PLAYLIST);
    assert_eq!(page_ids(&runtime), Some(songs(&[2, 1, 0])));
}

#[test]
fn the_cover_does_not_change_with_the_order() {
    let (mut runtime, executor, connector) = require_fixture(open_library(
        FakeLibrary::default().with_playlist_mosaic(),
        Settings::default(),
    ));
    let playlist = require_fixture(PlaylistId::try_from("playlist-0").ok());
    let detail = require_fixture(connector.library.playlist(&playlist).ok());
    let covers = mosaic_covers(&detail.tracks);
    let newest: Vec<_> = detail.tracks.iter().rev().cloned().collect();
    assert_ne!(mosaic_covers(&newest), covers);
    open_page(&mut runtime, &executor, LONG_PLAYLIST);
    choose(&mut runtime, &executor, NEWEST_FIRST);

    let browser = require_fixture(runtime.state.browser());
    let page = require_fixture(browser.playlist.as_ref());
    let area = CoverArea::owned(COVER_AREA, page.id.value());
    for cover in &covers {
        assert!(browser.covers.shows_cover(area, cover), "{cover} is shown");
    }
    assert!(matches!(
        page.page_cover(&runtime.state),
        crate::shell::ambience::PageCover::Art(cover) if Some(cover) == covers.first()
    ));
}

#[test]
fn deleting_a_playlist_forgets_its_order() {
    let (mut runtime, executor, connector) = open_default();
    open_page(&mut runtime, &executor, SHORT_PLAYLIST);
    choose(&mut runtime, &executor, NEWEST_FIRST);
    assert_eq!(saved(&connector), PlaylistSort::NewestFirst);

    delete_open_playlist(&mut runtime, &executor);

    assert_eq!(saved(&connector), PlaylistSort::PlaylistOrder);
}

#[test]
fn a_playlist_the_server_does_not_delete_keeps_its_order() {
    let (mut runtime, executor, connector) = require_fixture(open_library(
        FakeLibrary::default().rejecting_playlist_edits(),
        Settings::default(),
    ));
    open_page(&mut runtime, &executor, SHORT_PLAYLIST);
    choose(&mut runtime, &executor, NEWEST_FIRST);

    delete_open_playlist(&mut runtime, &executor);

    assert_eq!(saved(&connector), PlaylistSort::NewestFirst);
    assert_eq!(page_ids(&runtime), Some(songs(&[2, 1, 0])));
}

fn delete_open_playlist(runtime: &mut Runtime<Shell>, executor: &ManualExecutor) {
    click(runtime, MORE_ID);
    settle(runtime);
    press(runtime, Key::Backspace);
    click(runtime, CONFIRM_DELETE_ID);
    pump(runtime, executor);
    settle(runtime);
}
