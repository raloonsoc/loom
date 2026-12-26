use loom_domain::{AlbumId, CoverArtId};
use rune::Runtime;

use super::super::ALBUM_COVER_AREA;
use super::FIRST_ALBUM;
use crate::CoverArea;
use crate::fixtures::FakeLibrary;
use crate::shell::Shell;
use crate::shell::sidebar::LibraryView;
use crate::shell::test_support::{open_album_page, pump, settle};

fn page_area(runtime: &Runtime<Shell>) -> Option<CoverArea> {
    let browser = runtime.state.browser()?;
    let page = browser.album.as_ref()?;
    Some(CoverArea::owned(ALBUM_COVER_AREA, page.id.value()))
}

fn cover_id(id: &str) -> Option<CoverArtId> {
    CoverArtId::try_from(id).ok()
}

#[test]
fn the_album_page_shows_covers_in_an_area_owned_by_its_page() {
    let Some((runtime, _executor, _connector)) =
        open_album_page(FakeLibrary::default(), FIRST_ALBUM)
    else {
        unreachable!("the test setup is available");
    };
    let Some(area) = page_area(&runtime) else {
        unreachable!("the album page is open");
    };
    let Some(browser) = runtime.state.browser() else {
        unreachable!("the browser is open");
    };
    assert!(browser.covers.shows(area), "the page area is shown");
    let Some(album_cover) = cover_id("cover-0") else {
        unreachable!("the fixture cover is valid");
    };
    assert!(
        browser.covers.shows_cover(area, &album_cover),
        "the album cover belongs to the page area"
    );
    let Some(artist_cover) = cover_id("artist-cover-0") else {
        unreachable!("the fixture artist cover is valid");
    };
    assert!(
        browser.covers.shows_cover(area, &artist_cover),
        "the artist avatar belongs to the page area"
    );
}

#[test]
fn closing_the_album_page_hides_its_covers() {
    let Some((mut runtime, _executor, _connector)) =
        open_album_page(FakeLibrary::default(), FIRST_ALBUM)
    else {
        unreachable!("the test setup is available");
    };
    let Some(area) = page_area(&runtime) else {
        unreachable!("the album page is open");
    };
    assert!(
        runtime
            .state
            .browser()
            .is_some_and(|browser| browser.covers.shows(area))
    );
    runtime.update(|shell, _| shell.close_detail());
    settle(&mut runtime);
    assert!(
        !runtime
            .state
            .browser()
            .is_some_and(|browser| browser.covers.shows(area)),
        "closing the page hides its covers"
    );
}

#[test]
fn replacing_the_album_page_hides_the_old_covers() {
    let Some((mut runtime, executor, _connector)) =
        open_album_page(FakeLibrary::default(), FIRST_ALBUM)
    else {
        unreachable!("the test setup is available");
    };
    let Some(old_area) = page_area(&runtime) else {
        unreachable!("the album page is open");
    };
    assert!(
        runtime
            .state
            .browser()
            .is_some_and(|browser| browser.covers.shows(old_area))
    );
    let Some(second) = AlbumId::try_from("album-1").ok() else {
        unreachable!("the fixture album is valid");
    };
    runtime.update(move |shell, _| shell.open_album(second));
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let Some(new_area) = page_area(&runtime) else {
        unreachable!("the new album page is open");
    };
    assert_ne!(old_area, new_area);
    let Some(browser) = runtime.state.browser() else {
        unreachable!("the browser is open");
    };
    assert!(
        !browser.covers.shows(old_area),
        "the replaced page hides its old covers"
    );
    assert!(
        browser.covers.shows(new_area),
        "the new page shows its covers"
    );
    let Some(cover) = cover_id("cover-1") else {
        unreachable!("the fixture cover is valid");
    };
    assert!(browser.covers.shows_cover(new_area, &cover));
}

#[test]
fn leaving_the_album_page_hides_its_covers() {
    let Some((mut runtime, _executor, _connector)) =
        open_album_page(FakeLibrary::default(), FIRST_ALBUM)
    else {
        unreachable!("the test setup is available");
    };
    let Some(area) = page_area(&runtime) else {
        unreachable!("the album page is open");
    };
    assert!(
        runtime
            .state
            .browser()
            .is_some_and(|browser| browser.covers.shows(area))
    );
    runtime.update(|shell, tx| shell.show_view(LibraryView::Favorites, tx));
    settle(&mut runtime);
    assert!(
        !runtime
            .state
            .browser()
            .is_some_and(|browser| browser.covers.shows(area)),
        "leaving the page hides its covers"
    );
}
