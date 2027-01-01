use std::sync::Arc;

use loom_domain::{AlbumId, PlaylistId, Settings, StartView, Theme, WindowMaterial};
use loom_subsonic::AlbumListType;
use rune::{Key, KeyEvent, KeyPlatform, Mods, Runtime};

use super::{AlbumFilter, AlbumLoad, AlbumSlot, Browser, PageId};
use crate::ServerConnector;
use crate::background::Change;
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeConnector, FakeLibrary};
use crate::shell::sidebar::LibraryView;
use crate::shell::test_support::{click, library_runtime, open_library, pump, settle};
use crate::shell::{Page, Shell};

mod album_views;
mod kept;
mod refresh;
mod scroll;

pub(super) const FRAME: f64 = 1.0 / 60.0;
pub(super) const WHEEL_X: f32 = 600.0;
pub(super) const WHEEL_Y: f32 = 400.0;
pub(super) const SETTLE_FRAMES: f64 = 0.5;

pub(super) fn albums_settings() -> Settings {
    Settings {
        start_view: StartView::Albums,
        theme: Theme::Light,
        window_material: WindowMaterial::Opaque,
        ..Settings::default()
    }
}

pub(super) fn open_albums(
    library: FakeLibrary,
) -> Option<(Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>)> {
    open_library(library, albums_settings())
}

pub(super) fn manual_albums(
    library: FakeLibrary,
) -> Option<(Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>)> {
    let connector = Arc::new(FakeConnector::with_library(library));
    let connection: Arc<dyn ServerConnector> = Arc::clone(&connector) as Arc<dyn ServerConnector>;
    let (runtime, executor) = library_runtime(connection, albums_settings())?;
    Some((runtime, executor, connector))
}

pub(super) fn browser(runtime: &Runtime<Shell>) -> Option<&Browser> {
    runtime.state.browser()
}

pub(super) fn albums_list(runtime: &Runtime<Shell>) -> Option<&super::AlbumList> {
    let browser = browser(runtime)?;
    let page = browser.view_page(LibraryView::Albums)?;
    page.albums.as_ref()
}

pub(super) fn albums_snapshot(runtime: &Runtime<Shell>) -> Option<(usize, u64, AlbumLoad)> {
    albums_list(runtime).map(|list| (list.albums.len(), list.revision, list.load))
}

pub(super) fn first_album_id(runtime: &Runtime<Shell>) -> Option<AlbumId> {
    albums_list(runtime)?
        .albums
        .first()
        .map(|album| album.id.clone())
}

pub(super) fn albums_scroll_key(runtime: &Runtime<Shell>) -> Option<String> {
    Some(
        browser(runtime)?
            .view_page(LibraryView::Albums)?
            .scroll
            .key()
            .to_owned(),
    )
}

pub(super) fn filtered_id(runtime: &Runtime<Shell>) -> Option<PageId> {
    browser(runtime)?.filtered.as_ref().map(|page| page.id)
}

pub(super) fn filtered_albums_len(runtime: &Runtime<Shell>) -> Option<usize> {
    Some(browser(runtime)?.filtered.as_ref()?.albums.albums.len())
}

pub(super) fn filtered_first_album_id(runtime: &Runtime<Shell>) -> Option<AlbumId> {
    browser(runtime)?
        .filtered
        .as_ref()?
        .albums
        .albums
        .first()
        .map(|album| album.id.clone())
}

pub(super) fn album_page_id(runtime: &Runtime<Shell>) -> Option<PageId> {
    browser(runtime)?.album.as_ref().map(|page| page.id)
}

pub(super) fn artist_page_id(runtime: &Runtime<Shell>) -> Option<PageId> {
    browser(runtime)?.artist.as_ref().map(|page| page.id)
}

pub(super) fn scroll_y(runtime: &Runtime<Shell>, key: &str) -> f64 {
    runtime.scroll_offset_f64(key).map_or(0.0, |(_, y)| y)
}

pub(super) fn wheel(runtime: &mut Runtime<Shell>, delta: f32) {
    runtime.wheel(WHEEL_X, WHEEL_Y, delta);
    runtime.frame(FRAME);
    runtime.frame(SETTLE_FRAMES);
}

pub(super) fn press_f5(runtime: &mut Runtime<Shell>) {
    runtime.set_key_platform(KeyPlatform::Mac);
    runtime.key(KeyEvent {
        key: Key::Function(5),
        mods: Mods::default(),
    });
    runtime.frame(0.0);
}

#[test]
fn loads_every_album_page_from_the_server() {
    let Some((runtime, _executor, _connector)) = open_albums(FakeLibrary::with_albums(1_200))
    else {
        unreachable!("the test setup is available");
    };
    let list = albums_list(&runtime);
    assert_eq!(list.map(|list| list.albums.len()), Some(1_200));
    assert_eq!(list.map(|list| list.load), Some(AlbumLoad::Complete));
    assert_eq!(list.map(|list| list.revision), Some(3));
    assert_eq!(
        list.map(|list| list.count_label.as_str()),
        Some("1200 albums")
    );
}

#[test]
fn refresh_is_ignored_while_the_first_load_runs() {
    let Some((mut runtime, executor, connector)) = manual_albums(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    executor.hold(super::album_list::ALBUM_PAGE_TASK);
    pump(&mut runtime, &executor);
    assert_eq!(
        albums_list(&runtime).map(|list| list.load),
        Some(AlbumLoad::Loading)
    );
    assert!(executor.pending() > 0, "the first page is waiting");
    let requests = connector.library.album_requests().len();
    press_f5(&mut runtime);
    pump(&mut runtime, &executor);
    assert_eq!(
        connector.library.album_requests().len(),
        requests,
        "a refresh during the first load requests no album page"
    );
    assert_eq!(
        albums_list(&runtime).map(|list| list.load),
        Some(AlbumLoad::Loading)
    );

    executor.release();
    runtime.frame(0.0);
    pump(&mut runtime, &executor);
    assert_eq!(albums_snapshot(&runtime), Some((3, 1, AlbumLoad::Complete)));
}

#[test]
fn a_failed_refresh_keeps_the_albums() {
    let Some((mut runtime, executor, connector)) =
        manual_albums(FakeLibrary::default().fail_albums_after(1))
    else {
        unreachable!("the test setup is available");
    };
    pump(&mut runtime, &executor);
    let before = albums_snapshot(&runtime);
    assert_eq!(before, Some((3, 1, AlbumLoad::Complete)));

    press_f5(&mut runtime);
    pump(&mut runtime, &executor);
    assert_eq!(albums_snapshot(&runtime), before);
    assert_eq!(connector.library.album_requests().len(), 2);
}

#[test]
fn a_late_result_of_a_closed_or_replaced_page_is_ignored() {
    let Some((mut runtime, executor, connector)) = manual_albums(FakeLibrary::with_albums(30))
    else {
        unreachable!("the test setup is available");
    };
    pump(&mut runtime, &executor);
    let requests_before = connector.library.album_requests().len();

    executor.hold(super::album_list::ALBUM_PAGE_TASK);
    runtime.update(|shell, _| {
        shell.open_album_filter(AlbumFilter::Genre("Folk".into()));
    });
    runtime.frame(0.0);
    let closed = filtered_id(&runtime);
    assert!(closed.is_some());
    runtime.update(|shell, _| shell.close_details());
    runtime.frame(0.0);
    executor.release();
    runtime.frame(0.0);
    pump(&mut runtime, &executor);
    assert!(filtered_id(&runtime).is_none());
    assert_eq!(
        connector.library.album_requests().len(),
        requests_before,
        "the closed page's load never ran"
    );

    if let Some(closed) = closed {
        runtime.update(move |shell, _| {
            if let Some(owner) = shell.browser().map(|browser| browser.id) {
                let page = shell.apply_album_page(
                    owner,
                    AlbumSlot::Filtered,
                    closed,
                    AlbumListType::ByGenre("Folk".into()),
                    0,
                    Ok(Vec::new()),
                );
                assert_eq!(page, Change::Silent);
            }
        });
        runtime.frame(0.0);
        assert!(filtered_id(&runtime).is_none());
    }

    runtime.update(|shell, _| {
        shell.open_album_filter(AlbumFilter::Genre("Folk".into()));
    });
    runtime.frame(0.0);
    pump(&mut runtime, &executor);
    let old = filtered_id(&runtime);
    assert_eq!(filtered_albums_len(&runtime), Some(10));

    runtime.update(|shell, _| {
        shell.open_album_filter(AlbumFilter::Genre("Jazz".into()));
    });
    runtime.frame(0.0);
    pump(&mut runtime, &executor);
    let current = filtered_id(&runtime);
    let count = filtered_albums_len(&runtime);
    assert_ne!(old, current);
    assert_eq!(count, Some(10));

    if let (Some(old), Some(owner)) = (old, browser(&runtime).map(|browser| browser.id)) {
        runtime.update(move |shell, tx| {
            let stale = shell.apply_album_page(
                owner,
                AlbumSlot::Filtered,
                old,
                AlbumListType::ByGenre("Folk".into()),
                0,
                Ok(Vec::new()),
            );
            assert_eq!(stale, Change::Silent);
            let stale_refresh =
                shell.apply_album_refresh(owner, AlbumSlot::Filtered, old, Ok(Vec::new()), tx);
            assert_eq!(stale_refresh, Change::Silent);
        });
        runtime.frame(0.0);
    }
    assert_eq!(filtered_id(&runtime), current);
    assert_eq!(filtered_albums_len(&runtime), count);
}

#[test]
fn opening_the_same_album_twice_creates_a_new_owner() {
    let Some((mut runtime, _executor, _connector)) = open_albums(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    let Some(id) = first_album_id(&runtime) else {
        unreachable!("the test setup is available");
    };
    runtime.update(|shell, _| shell.open_album(id.clone()));
    settle(&mut runtime);
    let first = album_page_id(&runtime);
    runtime.update(|shell, _| shell.open_album(id));
    settle(&mut runtime);
    let second = album_page_id(&runtime);
    assert!(first.is_some());
    assert!(second.is_some());
    assert_ne!(first, second);
}

#[test]
fn a_refresh_replaces_all_albums_at_once_with_a_new_revision() {
    let Some((mut runtime, executor, connector)) = manual_albums(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    pump(&mut runtime, &executor);
    let before = albums_snapshot(&runtime);
    connector.library.add_album();
    press_f5(&mut runtime);
    assert_eq!(
        albums_snapshot(&runtime),
        before,
        "the old albums stay while the refresh runs"
    );
    pump(&mut runtime, &executor);
    let after = albums_snapshot(&runtime);
    assert_eq!(
        after.map(|(count, _, load)| (count, load)),
        Some((4, AlbumLoad::Complete))
    );
    assert!(after.is_some_and(|(_, revision, _)| revision > before.map_or(0, |(_, r, _)| r)));
}

#[test]
fn the_page_scroll_key_is_unique_per_page() {
    let Some((runtime, _executor, _connector)) = open_albums(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    let Some(browser) = browser(&runtime) else {
        unreachable!("the test setup is available");
    };
    let albums = browser
        .view_page(LibraryView::Albums)
        .map(|page| page.scroll.key().to_owned());
    let artists = browser
        .view_page(LibraryView::Artists)
        .map(|page| page.scroll.key().to_owned());
    assert!(albums.is_some());
    assert!(artists.is_some());
    assert_ne!(albums, artists);
}

#[test]
fn playlists_stay_open_on_their_view_and_close_on_another_view() {
    let Some((mut runtime, _executor, _connector)) = open_albums(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    let Some(playlist) = PlaylistId::try_from("playlist-0").ok() else {
        unreachable!("the test setup is available");
    };
    runtime.update(|shell, tx| shell.open_playlist(playlist.clone(), tx));
    settle(&mut runtime);
    assert_eq!(
        runtime.state.screen_page(),
        Some(Page::Library(LibraryView::Playlists))
    );
    let page = browser(&runtime).and_then(|browser| browser.playlist.as_ref().map(|page| page.id));
    assert!(page.is_some());
    assert_eq!(runtime.state.shown_page_id(), page);

    runtime.update(|shell, tx| shell.show_view(LibraryView::Playlists, tx));
    settle(&mut runtime);
    assert!(browser(&runtime).is_some_and(|browser| browser.playlist.is_some()));
    assert_eq!(runtime.state.shown_page_id(), page);

    runtime.update(|shell, tx| shell.show_view(LibraryView::Albums, tx));
    settle(&mut runtime);
    assert!(browser(&runtime).is_some_and(|browser| browser.playlist.is_none()));
    assert_eq!(
        runtime.state.screen_page(),
        Some(Page::Library(LibraryView::Albums))
    );
}

#[test]
fn a_click_opens_the_album_row() {
    let Some((mut runtime, _executor, _connector)) = open_albums(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    let Some(id) = first_album_id(&runtime) else {
        unreachable!("the test setup is available");
    };
    click(&mut runtime, id.as_ref());
    settle(&mut runtime);
    assert!(album_page_id(&runtime).is_some());
}
