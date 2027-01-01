use loom_domain::{PlaylistId, Settings};
use rune::Runtime;

use super::super::cover::COVER_AREA;
use super::open_page;
use crate::CoverArea;
use crate::MusicLibrary;
use crate::fixtures::FakeLibrary;
use crate::shell::Shell;
use crate::shell::playlist_mosaic::mosaic_covers;
use crate::shell::sidebar::LibraryView;
use crate::shell::test_support::{click, open_library, pump, require_fixture, settle};

const LONG_PLAYLIST: usize = 0;
const SHORT_PLAYLIST: usize = 1;

fn detail(connector: &crate::fixtures::FakeConnector, id: &str) -> loom_domain::PlaylistDetail {
    let playlist = require_fixture(PlaylistId::try_from(id).ok());
    require_fixture(connector.library.playlist(&playlist).ok())
}

fn page_cover_area(runtime: &Runtime<Shell>) -> CoverArea {
    let page = require_fixture(
        runtime
            .state
            .browser()
            .and_then(|browser| browser.playlist.as_ref()),
    );
    CoverArea::owned(COVER_AREA, page.id.value())
}

#[test]
fn the_playlist_header_cover_area_follows_the_page() {
    let (mut runtime, executor, connector) = require_fixture(open_library(
        FakeLibrary::default().with_playlist_covers(),
        Settings::default(),
    ));
    open_page(&mut runtime, &executor, SHORT_PLAYLIST);
    let area = page_cover_area(&runtime);
    let cover = require_fixture(detail(&connector, "playlist-1").playlist.cover_art);
    assert!(
        runtime
            .state
            .browser()
            .is_some_and(|browser| browser.covers.shows(area)),
        "the header shows its cover area"
    );
    assert!(
        runtime
            .state
            .browser()
            .is_some_and(|browser| browser.covers.shows_cover(area, &cover)),
        "the header cover belongs to the page area"
    );

    click(&mut runtime, LibraryView::Albums.entry_id());
    settle(&mut runtime);
    assert!(
        !runtime
            .state
            .browser()
            .is_some_and(|browser| browser.covers.shows(area)),
        "closing the page hides its cover area"
    );
}

#[test]
fn the_playlist_mosaic_uses_the_page_cover_area() {
    let (mut runtime, executor, connector) = require_fixture(open_library(
        FakeLibrary::default().with_playlist_mosaic(),
        Settings::default(),
    ));
    open_page(&mut runtime, &executor, LONG_PLAYLIST);
    let area = page_cover_area(&runtime);
    let expected = require_fixture(
        connector
            .library
            .playlist(&require_fixture(PlaylistId::try_from("playlist-0").ok()))
            .ok(),
    );
    let covers = mosaic_covers(&expected.tracks);
    assert_eq!(covers.len(), 4);
    for cover in &covers {
        assert!(
            runtime
                .state
                .browser()
                .is_some_and(|browser| browser.covers.shows_cover(area, cover)),
            "the mosaic cover {cover} belongs to the page area"
        );
    }
}

#[test]
fn the_playlist_table_cover_area_hides_when_the_page_closes() {
    let (mut runtime, executor, connector) = require_fixture(open_library(
        FakeLibrary::default().with_playlist_covers(),
        Settings::default(),
    ));
    open_page(&mut runtime, &executor, SHORT_PLAYLIST);
    let area = require_fixture(
        runtime
            .state
            .browser()
            .and_then(|browser| browser.playlist.as_ref())
            .map(|page| page.tracks.cover_area()),
    );
    let track_cover = require_fixture(
        detail(&connector, "playlist-1")
            .tracks
            .first()
            .and_then(|track| track.cover_art.clone()),
    );
    assert!(
        runtime
            .state
            .browser()
            .is_some_and(|browser| browser.covers.shows(area)),
        "the table shows its cover area"
    );
    assert!(
        runtime
            .state
            .browser()
            .is_some_and(|browser| browser.covers.shows_cover(area, &track_cover)),
        "the visible track cover belongs to the table area"
    );

    click(&mut runtime, LibraryView::Albums.entry_id());
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert!(
        !runtime
            .state
            .browser()
            .is_some_and(|browser| browser.covers.shows(area)),
        "closing the page hides the table cover area"
    );
}

#[test]
fn an_empty_playlist_page_does_not_keep_a_stale_cover_area() {
    let (mut runtime, executor, _connector) = require_fixture(open_library(
        FakeLibrary::default().with_playlist_covers(),
        Settings::default(),
    ));
    open_page(&mut runtime, &executor, LONG_PLAYLIST);
    let old_area = page_cover_area(&runtime);
    open_page(&mut runtime, &executor, SHORT_PLAYLIST);
    let new_area = page_cover_area(&runtime);
    assert_ne!(old_area, new_area);
    assert!(
        !runtime
            .state
            .browser()
            .is_some_and(|browser| browser.covers.shows(old_area)),
        "the old playlist page forgets its cover area"
    );
    assert!(
        runtime
            .state
            .browser()
            .is_some_and(|browser| browser.covers.shows(new_area)),
        "the new playlist page keeps its cover area"
    );
}

#[test]
fn reloading_a_playlist_replaces_its_mosaic_cover_area() {
    let (mut runtime, executor, connector) = require_fixture(open_library(
        FakeLibrary::default().with_playlist_mosaic(),
        Settings::default(),
    ));
    open_page(&mut runtime, &executor, LONG_PLAYLIST);
    let area = page_cover_area(&runtime);
    let playlist = require_fixture(PlaylistId::try_from("playlist-0").ok());
    let before = require_fixture(connector.library.playlist(&playlist).ok());
    let removed = require_fixture(before.tracks.first().map(|track| track.id.clone()));
    let edited = connector.library.update_playlist(
        &playlist,
        &loom_subsonic::PlaylistChanges {
            removed: vec![0],
            ..loom_subsonic::PlaylistChanges::default()
        },
    );
    assert!(edited.is_ok());
    let target = playlist.clone();
    runtime.update(move |shell, _| shell.reload_playlist_if_open(&target));
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    let after = require_fixture(connector.library.playlist(&playlist).ok());
    for cover in mosaic_covers(&after.tracks) {
        assert!(
            runtime
                .state
                .browser()
                .is_some_and(|browser| browser.covers.shows_cover(area, &cover)),
            "the refreshed mosaic cover {cover} belongs to the page area"
        );
    }
    let old_cover = require_fixture(
        before
            .tracks
            .iter()
            .find(|track| track.id == removed)
            .and_then(|track| track.cover_art.clone()),
    );
    assert!(
        !runtime
            .state
            .browser()
            .is_some_and(|browser| browser.covers.shows_cover(area, &old_cover)),
        "the removed track's cover leaves the page area"
    );
}

#[test]
fn a_small_mosaic_only_shows_its_first_cover_in_the_page_area() {
    let (mut runtime, executor, connector) = require_fixture(open_library(
        FakeLibrary::default().with_playlist_mosaic(),
        Settings::default(),
    ));
    open_page(&mut runtime, &executor, SHORT_PLAYLIST);
    let area = page_cover_area(&runtime);
    let expected = detail(&connector, "playlist-1");
    let covers = mosaic_covers(&expected.tracks);
    assert!(
        (2..4).contains(&covers.len()),
        "the short playlist has two or three distinct covers"
    );
    assert!(
        runtime
            .state
            .browser()
            .is_some_and(|browser| browser.covers.shows_cover(area, &covers[0])),
        "the first cover belongs to the page area"
    );
    for cover in &covers[1..] {
        assert!(
            !runtime
                .state
                .browser()
                .is_some_and(|browser| browser.covers.shows_cover(area, cover)),
            "the undrawn cover {cover} stays out of the page area"
        );
    }
}
