use std::time::SystemTime;

use loom_domain::{PlaylistId, Settings, TrackId};
use loom_subsonic::PlaylistChanges;
use rune::{Haptic, ImpactStrength, Key, KeyPlatform};

use super::super::{CONFIRM_DELETE_ID, LOAD_TASK, MORE_ID, PlaylistState, TRACKS_LIST_ID};
use super::{
    SHORT_PLAYLIST, browser, center, drag_row, open_default, open_page, open_unread, page_ids,
    page_titles, press, stored_ids, stored_titles,
};
use crate::MusicLibrary;
use crate::ServerConnector;
use crate::fixtures::{FakeLibrary, saved_server};
use crate::shell::known_pages::KnownPlaylist;
use crate::shell::library::open_session;
use crate::shell::playlist_shelf::entry_id;
use crate::shell::sidebar::LibraryView;
use crate::shell::test_support::{click, open_library, pump, require_fixture, settle};
use crate::shell::track_table::TableEdit;
use crate::shell::{LIBRARY_REFRESH_INTERVAL, Page};

#[test]
fn a_rejected_reorder_does_not_stay_on_screen() {
    let (mut runtime, executor, _connector) = require_fixture(open_library(
        FakeLibrary::default().rejecting_playlist_edits(),
        Settings::default(),
    ));
    open_page(&mut runtime, &executor, SHORT_PLAYLIST);
    let before = page_ids(&runtime);

    drag_row(&mut runtime, 2, 0);
    assert_ne!(
        page_ids(&runtime),
        before,
        "the reorder shows optimistically"
    );
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    assert_eq!(page_ids(&runtime), before);
}

#[test]
fn removing_one_of_two_copies_leaves_the_other_in_its_position() {
    let (mut runtime, executor, connector) = open_default();
    let playlist = require_fixture(PlaylistId::try_from("playlist-1").ok());
    let duplicate = require_fixture(TrackId::try_from("playlist-1-track-1").ok());
    let added = connector.library.update_playlist(
        &playlist,
        &PlaylistChanges {
            added: vec![duplicate],
            ..PlaylistChanges::default()
        },
    );
    assert!(added.is_ok(), "the server accepts the duplicate");
    open_page(&mut runtime, &executor, SHORT_PLAYLIST);
    assert_eq!(
        page_ids(&runtime),
        Some(vec![
            require_fixture(TrackId::try_from("playlist-1-track-0").ok()),
            require_fixture(TrackId::try_from("playlist-1-track-1").ok()),
            require_fixture(TrackId::try_from("playlist-1-track-2").ok()),
            require_fixture(TrackId::try_from("playlist-1-track-1").ok()),
        ])
    );
    assert_eq!(
        page_titles(&runtime),
        Some(vec![
            "Song 0".to_owned(),
            "Song 1".to_owned(),
            "Song 2".to_owned(),
            "Track 1 (Feat. Guest)".to_owned(),
        ])
    );

    runtime.update(|shell, _| {
        shell.edit_open_playlist(TableEdit::Remove(3));
    });
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    let expected_ids = vec![
        require_fixture(TrackId::try_from("playlist-1-track-0").ok()),
        require_fixture(TrackId::try_from("playlist-1-track-1").ok()),
        require_fixture(TrackId::try_from("playlist-1-track-2").ok()),
    ];
    assert_eq!(
        stored_ids(&connector, &playlist),
        Some(expected_ids.clone())
    );
    assert_eq!(page_ids(&runtime), Some(expected_ids));
    assert_eq!(
        page_titles(&runtime),
        Some(vec![
            "Song 0".to_owned(),
            "Song 1".to_owned(),
            "Song 2".to_owned(),
        ])
    );
}

#[test]
fn deleting_the_open_playlist_leaves_its_page() {
    let (mut runtime, executor, connector) = open_default();
    open_page(&mut runtime, &executor, SHORT_PLAYLIST);
    assert!(browser(&runtime).is_some_and(|browser| browser.playlist.is_some()));

    click(&mut runtime, MORE_ID);
    settle(&mut runtime);
    press(&mut runtime, Key::Backspace);
    assert!(
        browser(&runtime)
            .and_then(|browser| browser.playlist.as_ref())
            .is_some_and(|page| page.confirming_delete)
    );
    click(&mut runtime, CONFIRM_DELETE_ID);
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    assert_eq!(stored_titles(&connector, "Playlist 1"), None);
    assert!(browser(&runtime).is_some_and(|browser| browser.playlist.is_none()));
    assert_eq!(
        runtime.state.screen_page(),
        Some(Page::Library(LibraryView::Albums))
    );
    assert!(browser(&runtime).is_some_and(|browser| browser.playlist_shelf.selected.is_none()));
    assert!(runtime.find(&entry_id(1)).is_none());
    assert!(runtime.find(&entry_id(0)).is_some());
}

#[test]
fn a_late_answer_after_a_server_change_is_ignored() {
    let (mut runtime, executor, connector) = open_unread();
    let old_owner = require_fixture(browser(&runtime).map(|browser| browser.id));
    let playlist = require_fixture(PlaylistId::try_from("playlist-1").ok());
    let mut stale = require_fixture(connector.library.playlist(&playlist).ok());
    stale.playlist.name = "Stale".to_owned();
    stale.tracks.clear();

    executor.hold(LOAD_TASK);
    click(&mut runtime, &entry_id(SHORT_PLAYLIST));
    pump(&mut runtime, &executor);
    let old_page = browser(&runtime)
        .and_then(|browser| browser.playlist.as_ref())
        .map(|page| page.id);
    assert!(old_page.is_some());
    assert!(browser(&runtime).is_some_and(|browser| {
        browser
            .playlist
            .as_ref()
            .is_some_and(|page| matches!(page.state, PlaylistState::Loading))
    }));

    let server = require_fixture(saved_server().ok());
    let session = require_fixture(connector.resume(server).ok());
    runtime.update(move |shell, _| {
        open_session(
            shell,
            session,
            Page::Library(LibraryView::Albums),
            SystemTime::UNIX_EPOCH,
        );
    });
    executor.release();
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    open_page(&mut runtime, &executor, SHORT_PLAYLIST);
    let new_page = browser(&runtime)
        .and_then(|browser| browser.playlist.as_ref())
        .map(|page| (page.id, page.title.clone(), page_ids(&runtime)));
    assert!(new_page.is_some());

    let detail = stale;
    if let Some(old_page) = old_page {
        runtime.update(move |shell, _| {
            let change = shell.finish_playlist_load(
                old_owner,
                old_page,
                Ok((detail, KnownPlaylist::default())),
            );
            assert_eq!(change, crate::background::Change::Silent);
        });
    }
    runtime.frame(0.0);
    let after = browser(&runtime)
        .and_then(|browser| browser.playlist.as_ref())
        .map(|page| (page.id, page.title.clone(), page_ids(&runtime)));
    assert_eq!(after, new_page);
    assert_eq!(
        after.and_then(|(_, title, _)| title),
        Some("Playlist 1".to_owned())
    );
}

#[test]
fn an_open_playlist_follows_edits_made_elsewhere() {
    let (mut runtime, executor, connector) = open_default();
    open_page(&mut runtime, &executor, SHORT_PLAYLIST);
    let before = page_ids(&runtime).map(|ids| ids.len());
    let playlist = require_fixture(PlaylistId::try_from("playlist-1").ok());
    let added = require_fixture(TrackId::try_from("album-0-track-2").ok());
    let edited = connector.library.update_playlist(
        &playlist,
        &PlaylistChanges {
            added: vec![added],
            ..PlaylistChanges::default()
        },
    );
    assert!(edited.is_ok(), "the server applies the edit");

    executor.advance(LIBRARY_REFRESH_INTERVAL);
    runtime.frame(0.0);
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    let after = browser(&runtime).and_then(|browser| {
        let page = browser.playlist.as_ref()?;
        let count = browser
            .playlists
            .entries
            .iter()
            .find(|entry| entry.id == playlist)?
            .track_count;
        Some((page.tracks.tracks().len(), count))
    });
    let expected = before.map(|tracks| (tracks + 1, u32::try_from(tracks + 1).unwrap_or_default()));
    assert_eq!(after, expected);
}

#[test]
fn the_menu_removes_the_right_playlist_entry() {
    let (mut runtime, executor, connector) = open_default();
    let playlist = require_fixture(PlaylistId::try_from("playlist-1").ok());
    let duplicate = require_fixture(TrackId::try_from("playlist-1-track-1").ok());
    let added = connector.library.update_playlist(
        &playlist,
        &PlaylistChanges {
            added: vec![duplicate],
            ..PlaylistChanges::default()
        },
    );
    assert!(added.is_ok(), "the server accepts the duplicate");
    open_page(&mut runtime, &executor, SHORT_PLAYLIST);
    let (x, y) = center(&runtime, &format!("{TRACKS_LIST_ID}-3"));
    runtime.secondary_down(x, y);
    runtime.secondary_up(x, y);
    settle(&mut runtime);
    assert!(runtime.find(crate::shell::action_menu::MENU_KEY).is_some());

    runtime.set_key_platform(KeyPlatform::Mac);
    press(&mut runtime, Key::Backspace);
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    let expected_ids = vec![
        require_fixture(TrackId::try_from("playlist-1-track-0").ok()),
        require_fixture(TrackId::try_from("playlist-1-track-1").ok()),
        require_fixture(TrackId::try_from("playlist-1-track-2").ok()),
    ];
    assert_eq!(
        stored_ids(&connector, &playlist),
        Some(expected_ids.clone())
    );
    assert_eq!(page_ids(&runtime), Some(expected_ids));
}

#[test]
fn only_a_drop_in_a_new_place_taps_the_trackpad() {
    let (mut runtime, executor, _connector) = open_default();
    open_page(&mut runtime, &executor, SHORT_PLAYLIST);
    runtime.take_haptics();

    drag_row(&mut runtime, 2, 2);
    assert_eq!(runtime.take_haptics(), []);

    drag_row(&mut runtime, 2, 0);
    assert_eq!(
        runtime.take_haptics(),
        [Haptic::Impact(ImpactStrength::Light)]
    );
}
