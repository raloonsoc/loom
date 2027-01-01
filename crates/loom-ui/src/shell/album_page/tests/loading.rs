use loom_domain::{AlbumId, Favorite};
use rune::Runtime;

use super::super::load::ALBUM_DETAIL_TASK;
use super::super::{AlbumState, FILTER_ID};
use super::{FIRST_ALBUM, click_heart, favorite_of, page, track_target};
use crate::MusicLibrary;
use crate::background::Change;
use crate::fixtures::FakeLibrary;
use crate::fixtures::captures::SETTLED;
use crate::shell::Shell;
use crate::shell::annotation_sync::SET_FAVORITE_TASK;
use crate::shell::test_support::{
    albums_settings, open_album_page, open_library, pump, require_fixture, settle,
};

const UNLISTED_ALBUM: &str = "album-900";
const UNLISTED_TITLE: &str = "Album 00900";

fn open_unlisted(runtime: &mut Runtime<Shell>) {
    let album = require_fixture(AlbumId::try_from(UNLISTED_ALBUM).ok());
    runtime.update(|shell, _| shell.open_album(album));
    runtime.frame(0.0);
}

#[test]
fn an_unknown_album_shows_loading_until_the_server_replies() {
    let Some((mut runtime, executor, _connector)) =
        open_library(FakeLibrary::default(), albums_settings())
    else {
        unreachable!("the test setup is available");
    };
    executor.hold(ALBUM_DETAIL_TASK);
    open_unlisted(&mut runtime);
    assert!(matches!(
        page(&runtime).map(|page| &page.state),
        Some(AlbumState::Loading)
    ));
    assert_eq!(page(&runtime).and_then(|page| page.title.clone()), None);
    assert!(runtime.presented(FILTER_ID).is_none());
    assert_eq!(
        runtime
            .state
            .breadcrumb()
            .and_then(|breadcrumb| breadcrumb.leaf),
        None
    );
    executor.release();
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let Some(page) = page(&runtime) else {
        unreachable!("the album stays open");
    };
    assert!(matches!(page.state, AlbumState::Ready(_)));
    assert_eq!(page.title.as_deref(), Some(UNLISTED_TITLE));
    assert!(runtime.presented(FILTER_ID).is_some());
}

#[test]
fn an_unknown_album_that_fails_to_load_is_reported() {
    let Some((mut runtime, executor, _connector)) =
        open_library(FakeLibrary::default(), albums_settings())
    else {
        unreachable!("the test setup is available");
    };
    executor.refuse(ALBUM_DETAIL_TASK);
    open_unlisted(&mut runtime);
    settle(&mut runtime);
    let Some(page) = page(&runtime) else {
        unreachable!("the album stays open");
    };
    assert!(matches!(page.state, AlbumState::Failed));
    assert_eq!(page.title, None);
    assert!(runtime.presented(FILTER_ID).is_none());
}

#[test]
fn a_failed_reload_keeps_the_album_on_screen() {
    let Some((mut runtime, executor, _connector)) =
        open_album_page(FakeLibrary::default(), FIRST_ALBUM)
    else {
        unreachable!("the test setup is available");
    };
    let Some(opened) = page(&runtime) else {
        unreachable!("the album opens");
    };
    let page_id = opened.id;
    let title = opened.title.clone();
    executor.refuse(ALBUM_DETAIL_TASK);
    runtime.update(|shell, _| shell.refresh_library());
    settle(&mut runtime);
    let Some(current) = page(&runtime) else {
        unreachable!("the album stays open");
    };
    assert_eq!(current.id, page_id);
    assert!(matches!(current.state, AlbumState::Ready(_)));
    assert_eq!(current.title, title);
}

#[test]
fn a_late_reply_for_a_previous_album_does_not_change_the_current_one() {
    let Some((mut runtime, executor, connector)) =
        open_album_page(FakeLibrary::default(), FIRST_ALBUM)
    else {
        unreachable!("the test setup is available");
    };
    let Some(old_page) = page(&runtime).map(|page| page.id) else {
        unreachable!("the album opens");
    };
    let Some(owner) = runtime.state.browser().map(|browser| browser.id) else {
        unreachable!("the browser is open");
    };
    let Some(second) = AlbumId::try_from("album-1").ok() else {
        unreachable!("the fixture album is valid");
    };
    runtime.update(|shell, _| shell.open_album(second.clone()));
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    let Some(old_album) = AlbumId::try_from(FIRST_ALBUM).ok() else {
        unreachable!("the fixture album is valid");
    };
    let Some(artist) = loom_domain::ArtistId::try_from("artist-0").ok() else {
        unreachable!("the fixture artist is valid");
    };
    let Some(detail) = connector.library.album(&old_album).ok() else {
        unreachable!("the fixture album loads");
    };
    let Some(artist_detail) = connector.library.artist(&artist).ok() else {
        unreachable!("the fixture artist loads");
    };
    runtime.update(move |shell, _| {
        assert_eq!(
            shell.apply_album_detail(owner, old_page, Ok(detail)),
            Change::Silent
        );
        assert_eq!(
            shell.apply_album_artist_cover(owner, old_page, Ok(artist_detail)),
            Change::Silent
        );
    });
    runtime.frame(0.0);
    let Some(page) = page(&runtime) else {
        unreachable!("the current album stays open");
    };
    assert_eq!(page.album, second);
    let Some(album) = page.loaded() else {
        unreachable!("the current album loaded");
    };
    assert_eq!(album.title, "Album 00001");
    assert!(
        album
            .tracks
            .iter()
            .all(|track| track.id.as_ref().starts_with("album-1-"))
    );
}

#[test]
fn a_favorite_reply_still_updates_the_shared_state_after_switching_albums() {
    let Some((mut runtime, executor, _connector)) =
        open_album_page(FakeLibrary::default(), FIRST_ALBUM)
    else {
        unreachable!("the test setup is available");
    };
    executor.hold(SET_FAVORITE_TASK);
    click_heart(&mut runtime, 0);
    let Some(second) = AlbumId::try_from("album-1").ok() else {
        unreachable!("the fixture album is valid");
    };
    runtime.update(|shell, _| shell.open_album(second));
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    executor.release();
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    let Some(target) = track_target(0) else {
        unreachable!("the fixture track is valid");
    };
    let Some(browser) = runtime.state.browser() else {
        unreachable!("the browser is open");
    };
    assert_eq!(
        browser
            .annotations
            .favorite_for(&target, Favorite::Unstarred),
        Favorite::Starred
    );
    assert_eq!(favorite_of(&runtime, 0), Some(Favorite::Unstarred));
}

#[test]
fn the_album_scroll_is_kept_across_a_reload() {
    let Some((mut runtime, executor, _connector)) =
        open_album_page(FakeLibrary::default(), FIRST_ALBUM)
    else {
        unreachable!("the test setup is available");
    };
    runtime.set_viewport((800.0, 400.0), 1.0);
    runtime.frame(0.0);
    let Some(key) = page(&runtime).map(|page| page.scroll.key().to_owned()) else {
        unreachable!("the album opens");
    };
    runtime.wheel(500.0, 300.0, -120.0);
    runtime.frame(1.0 / 60.0);
    runtime.frame(SETTLED.as_secs_f64());
    let saved = runtime.scroll_offset_f64(&key).map_or(0.0, |(_, y)| y);
    assert!(saved > 0.0, "the album page scrolled");
    runtime.update(|shell, _| shell.refresh_library());
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(
        runtime.scroll_offset_f64(&key).map_or(0.0, |(_, y)| y),
        saved
    );
}
