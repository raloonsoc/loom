use loom_domain::ArtistId;
use rune::{Key, KeyEvent, KeyPlatform, Mods, Runtime};

use super::{
    FRAME, SETTLE_FRAMES, WHEEL_X, WHEEL_Y, album_page_id, albums_scroll_key, albums_snapshot,
    artist_page_id, browser, filtered_albums_len, filtered_first_album_id, filtered_id,
    first_album_id, open_albums, press_f5, scroll_y, wheel,
};
use crate::fixtures::FakeLibrary;
use crate::shell::sidebar::LibraryView;
use crate::shell::test_support::{click, pump, reset_view_renders, settle, view_renders};
use crate::shell::title_bar::REFRESH_ID;
use crate::shell::{AlbumFilter, PageId, Shell};

const ALBUM_COUNT: usize = 40;
const FILTER_ALBUM_COUNT: usize = 150;
const FILTER_GENRE: &str = "Folk";
const WHEEL_STEP: f32 = -30.0;
const FILTER_WHEEL_STEP: f32 = -120.0;
const TITLE_BAR_ROOT: &str = "title-bar-root";
const PAGE_KEY: &str = "page";

fn view_page_id(runtime: &Runtime<Shell>) -> Option<PageId> {
    browser(runtime)?
        .view_page(LibraryView::Albums)
        .map(|page| page.id)
}

fn open_filtered(
    runtime: &mut Runtime<Shell>,
    executor: &crate::background::manual::ManualExecutor,
    genre: &str,
) {
    let genre = genre.to_owned();
    runtime.update(move |shell, _| {
        shell.open_album_filter(AlbumFilter::Genre(genre));
    });
    settle(runtime);
    pump(runtime, executor);
    settle(runtime);
}

#[test]
fn going_back_restores_the_albums_scroll_on_the_first_frame() {
    let Some((mut runtime, _executor, _connector)) =
        open_albums(FakeLibrary::with_albums(ALBUM_COUNT))
    else {
        unreachable!("the test setup is available");
    };
    let view_page = view_page_id(&runtime);
    let Some(key) = albums_scroll_key(&runtime) else {
        unreachable!("the test setup is available");
    };
    assert_eq!(scroll_y(&runtime, &key), 0.0);
    wheel(&mut runtime, WHEEL_STEP);
    let saved = scroll_y(&runtime, &key);
    assert!(saved > 0.0, "the albums view scrolled");

    let Some(album) = first_album_id(&runtime) else {
        unreachable!("the test setup is available");
    };
    click(&mut runtime, album.as_ref());
    settle(&mut runtime);
    let album_page = album_page_id(&runtime);
    assert!(album_page.is_some());
    assert_ne!(album_page, view_page);

    click(&mut runtime, TITLE_BAR_ROOT);
    assert!(album_page_id(&runtime).is_none());
    assert_eq!(view_page_id(&runtime), view_page);
    assert_eq!(
        runtime.state.shown_page_id(),
        view_page,
        "going back shows the albums view again"
    );
    assert_eq!(
        scroll_y(&runtime, &key),
        saved,
        "the scroll is restored on the first frame"
    );
    runtime.frame(1.0);
    assert_eq!(
        scroll_y(&runtime, &key),
        saved,
        "the restore does not glide"
    );
}

#[test]
fn filter_artist_album_back_pops_layers_like_gpui_and_restores_scroll() {
    let Some((mut runtime, executor, _connector)) =
        open_albums(FakeLibrary::with_albums(FILTER_ALBUM_COUNT))
    else {
        unreachable!("the test setup is available");
    };
    let view_page = view_page_id(&runtime);
    open_filtered(&mut runtime, &executor, FILTER_GENRE);
    let Some(filtered) = filtered_id(&runtime) else {
        unreachable!("the test setup is available");
    };
    let Some(filter_key) = browser(&runtime)
        .and_then(|browser| browser.filtered.as_ref())
        .map(|page| page.scroll.key().to_owned())
    else {
        unreachable!("the test setup is available");
    };
    wheel(&mut runtime, FILTER_WHEEL_STEP);
    let saved = scroll_y(&runtime, &filter_key);
    assert!(saved > 0.0, "the filtered page scrolled");
    let filtered_count = filtered_albums_len(&runtime);

    let Some(artist) = ArtistId::try_from("artist-0").ok() else {
        unreachable!("the test setup is available");
    };
    runtime.update(|shell, _| shell.open_artist(artist));
    settle(&mut runtime);
    let artist_page = artist_page_id(&runtime);
    assert!(artist_page.is_some());
    assert!(browser(&runtime).is_some_and(|browser| browser.album.is_none()));
    assert_eq!(filtered_id(&runtime), Some(filtered));

    let Some(album) = filtered_first_album_id(&runtime) else {
        unreachable!("the test setup is available");
    };
    runtime.update(|shell, _| shell.open_album(album));
    settle(&mut runtime);
    let album_page = album_page_id(&runtime);
    assert!(album_page.is_some());
    assert_eq!(artist_page_id(&runtime), artist_page);
    assert_eq!(filtered_id(&runtime), Some(filtered));

    click(&mut runtime, TITLE_BAR_ROOT);
    assert!(album_page_id(&runtime).is_none());
    assert_eq!(artist_page_id(&runtime), artist_page);
    assert_eq!(filtered_id(&runtime), Some(filtered));
    assert_eq!(runtime.state.shown_page_id(), artist_page);
    assert_eq!(filtered_albums_len(&runtime), filtered_count);

    click(&mut runtime, TITLE_BAR_ROOT);
    assert!(artist_page_id(&runtime).is_none());
    assert_eq!(filtered_id(&runtime), Some(filtered));
    assert_eq!(runtime.state.shown_page_id(), Some(filtered));
    assert_eq!(
        scroll_y(&runtime, &filter_key),
        saved,
        "the filtered page scroll is restored on the first frame"
    );
    runtime.frame(1.0);
    assert_eq!(scroll_y(&runtime, &filter_key), saved);

    click(&mut runtime, TITLE_BAR_ROOT);
    assert!(filtered_id(&runtime).is_none());
    assert_eq!(view_page_id(&runtime), view_page);
    assert_eq!(runtime.state.shown_page_id(), view_page);
}

#[test]
fn scrolling_does_not_rebuild_the_view_on_each_tick() {
    let Some((mut runtime, _executor, _connector)) =
        open_albums(FakeLibrary::with_albums(ALBUM_COUNT))
    else {
        unreachable!("the test setup is available");
    };
    let Some(key) = albums_scroll_key(&runtime) else {
        unreachable!("the test setup is available");
    };
    runtime.frame(0.0);
    reset_view_renders();
    runtime.wheel(WHEEL_X, WHEEL_Y, -80.0);
    runtime.frame(FRAME);
    runtime.frame(FRAME);
    runtime.frame(SETTLE_FRAMES);
    runtime.wheel(WHEEL_X, WHEEL_Y, -20.0);
    runtime.frame(FRAME);
    runtime.frame(FRAME);
    assert!(scroll_y(&runtime, &key) > 0.0);
    assert_eq!(view_renders(), 0, "scrolling must not run the shell view");
}

#[test]
fn a_refresh_keeps_the_open_page_its_id_and_scroll() {
    let Some((mut runtime, executor, connector)) =
        open_albums(FakeLibrary::with_albums(ALBUM_COUNT))
    else {
        unreachable!("the test setup is available");
    };
    let Some(key) = albums_scroll_key(&runtime) else {
        unreachable!("the test setup is available");
    };
    wheel(&mut runtime, WHEEL_STEP);
    let saved = scroll_y(&runtime, &key);
    assert!(saved > 0.0);
    let page = runtime.state.shown_page_id();
    assert!(page.is_some());

    connector.library.add_album();
    press_f5(&mut runtime);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(runtime.state.shown_page_id(), page);
    assert_eq!(scroll_y(&runtime, &key), saved);
    assert_eq!(
        albums_snapshot(&runtime).map(|(count, _, _)| count),
        Some(ALBUM_COUNT + 1)
    );
}

#[test]
fn the_refresh_button_keeps_the_open_album_and_its_id() {
    let Some((mut runtime, executor, connector)) =
        open_albums(FakeLibrary::with_albums(ALBUM_COUNT))
    else {
        unreachable!("the test setup is available");
    };
    let Some(album) = first_album_id(&runtime) else {
        unreachable!("the test setup is available");
    };
    click(&mut runtime, album.as_ref());
    settle(&mut runtime);
    let page = album_page_id(&runtime);
    assert!(page.is_some());

    connector.library.add_album();
    click(&mut runtime, REFRESH_ID);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(album_page_id(&runtime), page);
    assert_eq!(runtime.state.shown_page_id(), page);
}

#[test]
fn a_refresh_keeps_the_filtered_scroll() {
    let Some((mut runtime, executor, connector)) =
        open_albums(FakeLibrary::with_albums(FILTER_ALBUM_COUNT))
    else {
        unreachable!("the test setup is available");
    };
    open_filtered(&mut runtime, &executor, FILTER_GENRE);
    let Some(filtered) = filtered_id(&runtime) else {
        unreachable!("the test setup is available");
    };
    let Some(key) = browser(&runtime)
        .and_then(|browser| browser.filtered.as_ref())
        .map(|page| page.scroll.key().to_owned())
    else {
        unreachable!("the test setup is available");
    };
    wheel(&mut runtime, FILTER_WHEEL_STEP);
    let saved = scroll_y(&runtime, &key);
    assert!(saved > 0.0);
    let count = filtered_albums_len(&runtime);

    connector.library.add_album();
    press_f5(&mut runtime);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(filtered_id(&runtime), Some(filtered));
    assert_eq!(scroll_y(&runtime, &key), saved);
    assert_eq!(filtered_albums_len(&runtime), count.map(|count| count + 1));
}

#[test]
fn opening_another_page_rises_into_place_and_refresh_does_not_replay_it() {
    let Some((mut runtime, executor, _connector)) =
        open_albums(FakeLibrary::with_albums(ALBUM_COUNT))
    else {
        unreachable!("the test setup is available");
    };
    settle(&mut runtime);
    let settled = runtime.presented(PAGE_KEY).map(|(rect, _)| rect[1]);
    assert!(settled.is_some());

    let Some(album) = first_album_id(&runtime) else {
        unreachable!("the test setup is available");
    };
    runtime.set_key_platform(KeyPlatform::Mac);
    assert!(runtime.try_click(album.as_ref()).is_ok());
    let entering = runtime.presented(PAGE_KEY).map(|(rect, _)| rect[1]);
    assert!(
        entering > settled,
        "the new page starts below the settled page: {entering:?} vs {settled:?}"
    );
    settle(&mut runtime);
    assert_eq!(
        runtime.presented(PAGE_KEY).map(|(rect, _)| rect[1]),
        settled
    );

    runtime.key(KeyEvent {
        key: Key::Function(5),
        mods: Mods::default(),
    });
    runtime.frame(0.0);
    assert_eq!(
        runtime.presented(PAGE_KEY).map(|(rect, _)| rect[1]),
        settled,
        "a refresh of the current page does not replay its entrance"
    );
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(
        runtime.presented(PAGE_KEY).map(|(rect, _)| rect[1]),
        settled
    );
}
