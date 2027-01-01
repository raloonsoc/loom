use std::sync::Arc;
use std::time::SystemTime;

use loom_domain::{AlbumId, Artist, ArtistId, ArtistInfo, CoverArtId, CreditedArtist, Favorite};
use rune::{Key, KeyEvent, Mods, Runtime};

use super::super::load::DETAIL_TASK;
use super::{
    ARTIST, ARTIST_HEART_ID, artist_favorite, artist_page_id, artist_settings, browser,
    open_artist, page, require_fixture,
};
use crate::MusicLibrary;
use crate::ServerConnector;
use crate::background::Change;
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeConnector, FakeLibrary, saved_server};
use crate::shell::MenuTarget;
use crate::shell::Shell;
use crate::shell::test_support::{click, library_runtime, pump, settle};
use crate::shell::title_bar::REFRESH_ID;

const PORTRAIT_AREA: &str = "artist-portrait";
const ALBUMS_AREA: &str = "artist-page-albums";
const SIMILAR_AREA: &str = "artist-page-similar";
const SET_FAVORITE_TASK: &str = "loom-menu-set-favorite";
const TOP_SONG_COVER: &str = "top-song-cover";
const LATE_TOP_SONG_COVER: &str = "late-top-song-cover";
const SIMILAR_COVER: &str = "similar-cover";
const SECOND_ARTIST: &str = "artist-1";
const GUEST_ARTIST: &str = "Guest";

fn manual_library(
    library: FakeLibrary,
) -> Option<(Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>)> {
    let connector = Arc::new(FakeConnector::with_library(library));
    let connection: Arc<dyn ServerConnector> = Arc::clone(&connector) as Arc<dyn ServerConnector>;
    let (runtime, executor) = library_runtime(connection, artist_settings())?;
    Some((runtime, executor, connector))
}

fn album_id(index: usize) -> AlbumId {
    require_fixture(AlbumId::try_from(format!("album-{index}")).ok())
}

fn covered_track(cover: &str) -> Option<loom_domain::Track> {
    let album = album_id(0);
    let track = FakeLibrary::tracks(&album).ok()?.into_iter().next()?;
    Some(loom_domain::Track {
        cover_art: Some(CoverArtId::try_from(cover).ok()?),
        ..track
    })
}

#[test]
fn leaving_the_artist_page_hides_its_cover_areas() {
    let Some((mut runtime, executor, _connector)) = open_artist(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    let owner = require_fixture(page(&runtime)).id.value();
    let portrait = crate::CoverArea::owned(PORTRAIT_AREA, owner);
    let albums = crate::CoverArea::owned(ALBUMS_AREA, owner);
    assert!(
        browser(&runtime).is_some_and(|browser| browser.covers.shows(portrait)),
        "the portrait is shown"
    );
    assert!(
        browser(&runtime).is_some_and(|browser| browser.covers.shows(albums)),
        "the album covers are shown"
    );

    runtime.update(|shell, _| shell.open_album(album_id(0)));
    settle(&mut runtime);
    assert!(
        !browser(&runtime).is_some_and(|browser| browser.covers.shows(portrait)),
        "an album page opened over the artist hides the portrait"
    );
    assert!(
        !browser(&runtime).is_some_and(|browser| browser.covers.shows(albums)),
        "an album page opened over the artist hides the album covers"
    );

    click(&mut runtime, "title-bar-root");
    settle(&mut runtime);
    assert!(
        browser(&runtime).is_some_and(|browser| browser.covers.shows(portrait)),
        "returning to the artist shows the portrait again"
    );

    let second = require_fixture(ArtistId::try_from(SECOND_ARTIST).ok());
    runtime.update(|shell, _| shell.open_artist(second));
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert!(
        !browser(&runtime).is_some_and(|browser| browser.covers.shows(portrait)),
        "replacing the page hides the previous portrait"
    );
    assert!(
        !browser(&runtime).is_some_and(|browser| browser.covers.shows(albums)),
        "replacing the page hides the previous album covers"
    );
    let replacement = require_fixture(page(&runtime)).id.value();
    let replacement_albums = crate::CoverArea::owned(ALBUMS_AREA, replacement);
    assert!(
        browser(&runtime).is_some_and(|browser| browser.covers.shows(replacement_albums)),
        "the new artist page shows its album covers"
    );

    click(&mut runtime, "title-bar-root");
    settle(&mut runtime);
    assert!(
        !browser(&runtime).is_some_and(|browser| browser.covers.shows(replacement_albums)),
        "closing the artist page hides its album covers"
    );
}

#[test]
fn a_refresh_that_empties_a_section_forgets_its_cover_area() {
    let Some((mut runtime, executor, connector)) = open_artist(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    let owner = require_fixture(browser(&runtime).map(|browser| browser.id));
    let artist = require_fixture(ArtistId::try_from(ARTIST).ok());
    let page_id = require_fixture(artist_page_id(&runtime));
    let albums = crate::CoverArea::owned(ALBUMS_AREA, page_id.value());
    assert!(
        browser(&runtime).is_some_and(|browser| browser.covers.shows(albums)),
        "the album covers are shown"
    );

    let mut detail = require_fixture(connector.library.artist(&artist).ok());
    detail.albums.clear();
    let reply = artist.clone();
    runtime.update(move |shell, _| {
        assert_eq!(
            shell.apply_artist_detail(owner, page_id, &reply, Ok(detail)),
            Change::Visible
        );
    });
    runtime.frame(0.0);
    settle(&mut runtime);
    assert!(
        !browser(&runtime).is_some_and(|browser| browser.covers.shows(albums)),
        "the empty albums section forgets its cover area"
    );

    let similar = crate::CoverArea::owned(SIMILAR_AREA, page_id.value());
    let similar_artist = Artist {
        id: require_fixture(ArtistId::try_from(SECOND_ARTIST).ok()),
        name: "Artist 1".to_owned(),
        album_count: Some(1),
        cover_art: CoverArtId::try_from(SIMILAR_COVER).ok(),
        favorite: Favorite::Unstarred,
    };
    let info = ArtistInfo {
        biography: Some("A biography".to_owned()),
        similar_artists: vec![similar_artist],
        last_fm_url: None,
        music_brainz_id: None,
    };
    let reply = artist.clone();
    runtime.update(move |shell, _| {
        assert_eq!(
            shell.apply_artist_info(owner, page_id, &reply, Ok(info)),
            Change::Visible
        );
    });
    runtime.frame(0.0);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let similar_cover = require_fixture(CoverArtId::try_from(SIMILAR_COVER).ok());
    assert!(
        browser(&runtime)
            .is_some_and(|browser| browser.covers.shows_cover(similar, &similar_cover)),
        "the similar artist cover joins its area"
    );

    runtime.update(move |shell, _| {
        assert_eq!(
            shell.apply_artist_info(owner, page_id, &artist, Ok(ArtistInfo::default())),
            Change::Visible
        );
    });
    runtime.frame(0.0);
    settle(&mut runtime);
    assert!(
        !browser(&runtime).is_some_and(|browser| browser.covers.shows(similar)),
        "the empty similar artists section forgets its cover area"
    );
}

#[test]
fn top_songs_covers_are_requested_by_the_visible_rows_only() {
    let Some((mut runtime, executor, connector)) = open_artist(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    let owner = require_fixture(browser(&runtime).map(|browser| browser.id));
    let page_id = require_fixture(artist_page_id(&runtime));
    let first = require_fixture(covered_track(TOP_SONG_COVER));
    let first_cover = require_fixture(CoverArtId::try_from(TOP_SONG_COVER).ok());

    runtime.update(move |shell, _| {
        assert_eq!(
            shell.apply_artist_top_songs(owner, page_id, Ok(vec![first])),
            Change::Visible
        );
    });
    runtime.frame(0.0);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(
        connector.library.cover_fetches().get(&first_cover),
        Some(&1),
        "the visible top-song row requests its cover once"
    );

    runtime.update(|shell, _| shell.open_album(album_id(0)));
    settle(&mut runtime);
    let late = require_fixture(covered_track(LATE_TOP_SONG_COVER));
    let late_cover = require_fixture(CoverArtId::try_from(LATE_TOP_SONG_COVER).ok());
    runtime.update(move |shell, _| {
        assert_eq!(
            shell.apply_artist_top_songs(owner, page_id, Ok(vec![late])),
            Change::Visible
        );
    });
    runtime.frame(0.0);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert!(
        !connector.library.cover_fetches().contains_key(&late_cover),
        "a top-songs load that ends behind another page requests no covers"
    );
    assert_eq!(
        connector.library.cover_fetches().get(&first_cover),
        Some(&1),
        "the visible row still requested its cover once"
    );
}

#[test]
fn a_refreshed_artist_shows_the_favorite_state_of_the_server_after_a_settled_toggle() {
    let Some((mut runtime, executor, _connector)) = open_artist(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    assert_eq!(artist_favorite(&runtime), Some(Favorite::Unstarred));
    click(&mut runtime, ARTIST_HEART_ID);
    pump(&mut runtime, &executor);
    assert_eq!(artist_favorite(&runtime), Some(Favorite::Starred));

    click(&mut runtime, REFRESH_ID);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(
        artist_favorite(&runtime),
        Some(Favorite::Unstarred),
        "the refresh shows the favorite state from the server"
    );
}

#[test]
fn loading_an_artist_keeps_unrelated_favorites_in_the_menu() {
    let Some((mut runtime, executor, _connector)) = manual_library(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let track = require_fixture(
        FakeLibrary::tracks(&album_id(0))
            .ok()
            .and_then(|tracks| tracks.into_iter().next()),
    );
    let target = MenuTarget::track(track);
    runtime.update(|shell, tx| shell.open_action_menu(target.clone(), (40.0, 40.0), tx));
    settle(&mut runtime);
    runtime.key(KeyEvent {
        key: Key::Text("l".into()),
        mods: Mods::default(),
    });
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(runtime.state.menu_favorite(&target), Favorite::Starred);

    let artist = require_fixture(ArtistId::try_from(ARTIST).ok());
    runtime.update(|shell, _| shell.open_artist(artist));
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(
        runtime.state.menu_favorite(&target),
        Favorite::Starred,
        "loading the artist keeps unrelated favorites in the menu"
    );
}

#[test]
fn an_in_flight_favorite_toggle_survives_an_artist_refresh() {
    let Some((mut runtime, executor, _connector)) = manual_library(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let artist = require_fixture(ArtistId::try_from(ARTIST).ok());
    runtime.update(|shell, _| shell.open_artist(artist));
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    executor.hold(SET_FAVORITE_TASK);
    click(&mut runtime, ARTIST_HEART_ID);
    assert_eq!(artist_favorite(&runtime), Some(Favorite::Starred));
    click(&mut runtime, REFRESH_ID);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(
        artist_favorite(&runtime),
        Some(Favorite::Starred),
        "the pending toggle keeps overriding the refreshed detail"
    );
    executor.release();
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(artist_favorite(&runtime), Some(Favorite::Starred));
}

#[test]
fn a_credited_artist_without_id_is_plain_text_and_not_a_link() {
    let credited = vec![
        CreditedArtist {
            id: ArtistId::try_from(SECOND_ARTIST).ok(),
            name: "Artist 1".to_owned(),
        },
        CreditedArtist {
            id: None,
            name: GUEST_ARTIST.to_owned(),
        },
    ];
    let Some((runtime, _executor, _connector)) =
        open_artist(FakeLibrary::with_top_song_artists(credited).with_albums_per_artist(3))
    else {
        unreachable!("the test setup is available");
    };
    assert_ne!(
        runtime.find_all_by_role("link", "Artist 1").len(),
        0,
        "the identified artist is a link"
    );
    assert!(
        runtime.find_all_by_role("link", GUEST_ARTIST).is_empty(),
        "the artist without an id is not a link"
    );
    let guest = runtime
        .elements()
        .into_iter()
        .filter(|element| element.text.as_deref() == Some(GUEST_ARTIST))
        .collect::<Vec<_>>();
    assert_ne!(guest.len(), 0, "the guest artist name is drawn");
    assert!(guest.iter().all(|element| !element.focusable));
}

#[test]
fn a_late_artist_answer_after_a_server_switch_is_dropped() {
    let Some((mut runtime, executor, connector)) = manual_library(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let artist = require_fixture(ArtistId::try_from(ARTIST).ok());
    executor.hold(DETAIL_TASK);
    runtime.update(|shell, _| shell.open_artist(artist.clone()));
    runtime.frame(0.0);
    let old_owner = require_fixture(browser(&runtime).map(|browser| browser.id));
    let old_page = require_fixture(artist_page_id(&runtime));

    let server = require_fixture(saved_server().ok());
    let session = require_fixture(connector.resume(server).ok());
    let page = require_fixture(runtime.state.screen_page());
    runtime.update(move |shell, _| {
        crate::shell::library::open_session(shell, session, page, SystemTime::now());
    });
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let new_owner = require_fixture(browser(&runtime).map(|browser| browser.id));
    assert_ne!(old_owner, new_owner);

    executor.release();
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let current = require_fixture(browser(&runtime));
    assert_eq!(current.id, new_owner);
    assert!(
        current.artist.is_none(),
        "the previous server's artist reply is not applied"
    );
    assert_eq!(runtime.state.breadcrumb().and_then(|b| b.leaf), None);

    let stale = require_fixture(connector.library.artist(&artist).ok());
    runtime.update(move |shell, _| {
        assert_eq!(
            shell.apply_artist_detail(old_owner, old_page, &artist, Ok(stale)),
            Change::Silent
        );
    });
    runtime.frame(0.0);
    assert!(require_fixture(browser(&runtime)).artist.is_none());
}
