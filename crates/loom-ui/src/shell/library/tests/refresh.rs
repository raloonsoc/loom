use loom_domain::{ArtistId, MusicFolderId, PlaylistId};
use loom_subsonic::AlbumListType;
use rune::Runtime;

use super::{
    album_page_id, albums_list, albums_scroll_key, albums_settings, artist_page_id, browser,
    filtered_id, first_album_id, manual_albums, open_albums, press_f5, scroll_y, wheel,
};
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeConnector, FakeLibrary};
use crate::shell::library::{AlbumLoad, AlbumSlot, PageId};
use crate::shell::sidebar::LibraryView;
use crate::shell::test_support::{open_library, pump, settle};
use crate::shell::{AlbumFilter, LIBRARY_REFRESH_INTERVAL, Page, SettingsSection, Shell};

const ALBUM_COUNT: usize = 40;
const WHEEL_STEP: f32 = -30.0;
const GENRE: &str = "Folk";
const PAGE_KEY: &str = "page";

type Layers = (Option<PageId>, Option<PageId>, Option<PageId>);

fn layers(runtime: &Runtime<Shell>) -> Layers {
    (
        filtered_id(runtime),
        artist_page_id(runtime),
        album_page_id(runtime),
    )
}

fn open_every_layer(runtime: &mut Runtime<Shell>, executor: &ManualExecutor) -> Layers {
    let artist = ArtistId::try_from("artist-0").ok();
    let album = first_album_id(runtime);
    assert!(artist.is_some() && album.is_some());
    runtime.update(|shell, _| {
        shell.open_album_filter(AlbumFilter::Genre(GENRE.into()));
        if let Some(artist) = artist {
            shell.open_artist(artist);
        }
        if let Some(album) = album {
            shell.open_album(album);
        }
    });
    pump(runtime, executor);
    settle(runtime);
    let opened = layers(runtime);
    assert!(matches!(opened, (Some(_), Some(_), Some(_))));
    opened
}

fn genre_requests(connector: &FakeConnector) -> usize {
    connector
        .library
        .album_requests()
        .iter()
        .filter(|list| **list == AlbumListType::ByGenre(GENRE.into()))
        .count()
}

fn refresh_on_time(runtime: &mut Runtime<Shell>, executor: &ManualExecutor) {
    executor.advance(LIBRARY_REFRESH_INTERVAL);
    runtime.frame(0.0);
    pump(runtime, executor);
    settle(runtime);
}

#[test]
fn the_timed_refresh_keeps_every_open_layer() {
    let Some((mut runtime, executor, _connector)) = open_albums(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    let opened = open_every_layer(&mut runtime, &executor);
    refresh_on_time(&mut runtime, &executor);
    assert_eq!(layers(&runtime), opened);
}

#[test]
fn the_timed_refresh_keeps_the_open_view() {
    let Some((mut runtime, executor, _connector)) = open_albums(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    runtime.update(|shell, tx| shell.show_view(LibraryView::Genres, tx));
    settle(&mut runtime);
    let page = runtime.state.shown_page_id();
    assert!(page.is_some());
    refresh_on_time(&mut runtime, &executor);
    assert_eq!(runtime.state.shown_page_id(), page);
    assert_eq!(
        runtime.state.screen_page(),
        Some(Page::Library(LibraryView::Genres))
    );
}

#[test]
fn a_refresh_keeps_the_open_playlist() {
    let Some((mut runtime, executor, _connector)) = open_albums(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    let Ok(playlist) = PlaylistId::try_from("playlist-0") else {
        unreachable!("the test setup is available");
    };
    runtime.update(|shell, tx| shell.open_playlist(playlist, tx));
    settle(&mut runtime);
    let page = runtime.state.shown_page_id();
    assert!(page.is_some());

    press_f5(&mut runtime);
    pump(&mut runtime, &executor);
    assert_eq!(runtime.state.shown_page_id(), page);
    refresh_on_time(&mut runtime, &executor);
    assert_eq!(runtime.state.shown_page_id(), page);
}

#[test]
fn choosing_a_folder_reloads_the_filter_and_keeps_every_open_layer() {
    let Some((mut runtime, executor, connector)) =
        open_library(FakeLibrary::with_music_folders(), albums_settings())
    else {
        unreachable!("the test setup is available");
    };
    let opened = open_every_layer(&mut runtime, &executor);
    let requests = genre_requests(&connector);
    let folder: Option<MusicFolderId> = browser(&runtime)
        .and_then(|browser| browser.folders.choices().first())
        .map(|folder| folder.id.clone());
    assert!(folder.is_some());

    runtime.update(|shell, _| shell.choose_music_folder(folder));
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(layers(&runtime), opened);
    assert_eq!(genre_requests(&connector), requests + 1);
}

#[test]
fn switching_view_closes_the_album_and_keeps_the_albums_scroll() {
    let Some((mut runtime, executor, _connector)) =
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
    open_every_layer(&mut runtime, &executor);

    runtime.update(|shell, tx| shell.show_view(LibraryView::Genres, tx));
    settle(&mut runtime);
    assert_eq!(layers(&runtime), (None, None, None));

    runtime.update(|shell, tx| shell.show_view(LibraryView::Albums, tx));
    runtime.frame(0.0);
    assert_eq!(albums_scroll_key(&runtime), Some(key.clone()));
    assert_eq!(scroll_y(&runtime, &key), saved);
}

#[test]
fn opening_settings_keeps_the_open_layers() {
    let Some((mut runtime, executor, _connector)) = open_albums(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    let opened = open_every_layer(&mut runtime, &executor);
    runtime.update(|shell, tx| shell.open_settings(SettingsSection::General, tx));
    settle(&mut runtime);
    assert_eq!(layers(&runtime), opened);
}

#[test]
fn every_settings_section_starts_at_the_top() {
    let Some((mut runtime, _executor, _connector)) = open_albums(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    runtime.update(|shell, tx| shell.open_settings(SettingsSection::General, tx));
    let general = runtime.state.settings_scroll.key().to_owned();
    runtime.update(|shell, tx| shell.open_settings(SettingsSection::Playback, tx));
    assert_ne!(runtime.state.settings_scroll.key(), general);
}

#[test]
fn settings_do_not_replay_their_entrance_when_the_server_connects() {
    let Some((mut runtime, executor, _connector)) = manual_albums(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    runtime.update(|shell, tx| shell.open_settings(SettingsSection::General, tx));
    settle(&mut runtime);
    let settled = runtime.presented(PAGE_KEY);
    assert!(settled.is_some());
    assert!(
        browser(&runtime).is_none(),
        "the server is still connecting"
    );

    executor.run_pending();
    runtime.frame(0.0);
    assert!(browser(&runtime).is_some());
    assert_eq!(runtime.presented(PAGE_KEY), settled);
}

#[test]
fn albums_added_above_the_viewport_keep_the_scroll_offset() {
    let Some((mut runtime, _executor, _connector)) =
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
    let ids = browser(&runtime).and_then(|browser| {
        let page = browser.view_page(LibraryView::Albums)?;
        Some((browser.id, page.id))
    });
    let albums = albums_list(&runtime).map(|list| {
        let mut albums = list.albums.clone();
        albums.rotate_right(2);
        albums
    });
    let (Some((owner, page)), Some(albums)) = (ids, albums) else {
        unreachable!("the test setup is available");
    };
    runtime.update(move |shell, tx| {
        shell.apply_album_refresh(
            owner,
            AlbumSlot::View(LibraryView::Albums),
            page,
            Ok(albums),
            tx,
        );
    });
    settle(&mut runtime);
    assert_eq!(scroll_y(&runtime, &key), saved);
}

#[test]
fn a_failed_first_load_is_reported_as_failed() {
    let Some((mut runtime, executor, _connector)) =
        manual_albums(FakeLibrary::default().fail_albums_after(0))
    else {
        unreachable!("the test setup is available");
    };
    pump(&mut runtime, &executor);
    assert_eq!(
        albums_list(&runtime).map(|list| list.load),
        Some(AlbumLoad::Failed)
    );
}
