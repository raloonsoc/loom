mod pages;

use std::sync::{Arc, Mutex};

use loom_cache::LibraryStore;
use loom_domain::{AlbumId, AlbumSort, HomeShelf, MusicFolderId, Settings, StartView};
use loom_subsonic::{AlbumListType, StarTarget};
use rune::Runtime;

use super::{albums_list, albums_scroll_key, albums_settings, browser, scroll_y, wheel};
use crate::background::manual::ManualExecutor;
use crate::fixtures::{
    AUDIOBOOKS_FOLDER, FakeConnector, FakeLibrary, TemporaryCovers, empty_copy, saved_server,
};
use crate::shell::library::AlbumLoad;
use crate::shell::library::album_list::ALBUM_PAGE_TASK;
use crate::shell::library::server_link::{KEPT_LIBRARY_NOTICE, REACH_INTERVAL, REACH_TASK};
use crate::shell::sidebar::{CONNECTION_ENTRY_ID, LibraryView};
use crate::shell::test_support::{click, library_runtime, pump, settle};
use crate::shell::{LibraryContent, Screen, Shell};
use crate::{ConnectError, CoverTint, KeptLibrary, ServerConnector, ServerLink};

const ALBUMS: usize = 40;
const WHEEL_STEP: f32 = -200.0;

const FIRST_MIX: &str = "home-mix-0";
const FIRST_RECENTLY_ADDED: &str = "home-recently-added-0";

type Copy = Arc<Mutex<LibraryStore>>;
type Opened = (Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>);

fn home_settings() -> Settings {
    Settings {
        start_view: StartView::Home,
        ..Settings::default()
    }
}

fn open_held(library: FakeLibrary, copy: &Copy, settings: Settings) -> Opened {
    let connector = FakeConnector::with_library(library).with_copy(Arc::clone(copy));
    open_connector(connector, settings)
}

fn open_connector(connector: FakeConnector, settings: Settings) -> Opened {
    let connector = Arc::new(connector);
    let connection = Arc::clone(&connector) as Arc<dyn ServerConnector>;
    let Some((mut runtime, executor)) = library_runtime(connection, settings) else {
        unreachable!("the test setup is available");
    };
    executor.hold(REACH_TASK);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    (runtime, executor, connector)
}

fn connect(runtime: &mut Runtime<Shell>, executor: &ManualExecutor) {
    executor.release();
    pump(runtime, executor);
    settle(runtime);
}

fn open(library: FakeLibrary, copy: &Copy, settings: Settings) -> Opened {
    let mut opened = open_held(library, copy, settings);
    connect(&mut opened.0, &opened.1);
    opened
}

fn copy_of(library: FakeLibrary, settings: Settings) -> Copy {
    let copy = empty_copy();
    drop(open(library, &copy, settings));
    copy
}

fn kept(copy: &Copy) -> KeptLibrary {
    let Ok(server) = saved_server() else {
        unreachable!("the fixture server is available");
    };
    KeptLibrary::new(Arc::clone(copy), server.id)
}

fn album_ids(runtime: &Runtime<Shell>) -> Vec<String> {
    albums_list(runtime)
        .into_iter()
        .flat_map(|list| &list.albums)
        .map(|album| album.id.to_string())
        .collect()
}

fn link(runtime: &Runtime<Shell>) -> Option<ServerLink> {
    browser(runtime).map(|browser| browser.link)
}

fn failure(runtime: &Runtime<Shell>) -> Option<ConnectError> {
    match &runtime.state.screen {
        Screen::Library {
            content: LibraryContent::Failed(error),
            ..
        } => Some(*error),
        _ => None,
    }
}

#[test]
fn the_library_is_there_before_the_server_answers() {
    let copy = copy_of(FakeLibrary::with_albums(ALBUMS), home_settings());

    let (mut runtime, _executor, connector) =
        open_held(FakeLibrary::with_albums(ALBUMS), &copy, home_settings());

    assert_eq!(link(&runtime), Some(ServerLink::Connecting));
    assert_eq!(connector.library.album_requests().len(), 0);
    assert!(runtime.presented("home-featured-play").is_some());
    assert!(
        browser(&runtime).is_some_and(|browser| !browser.playlists.entries.is_empty()),
        "the playlists of the last time are in the sidebar"
    );
    click(&mut runtime, LibraryView::Albums.entry_id());
    assert!(runtime.presented("album-0").is_some());
    click(&mut runtime, LibraryView::Artists.entry_id());
    assert!(runtime.presented("artist-grid").is_some());
}

#[test]
fn the_first_time_waits_for_the_server() {
    let (runtime, ..) = open_held(
        FakeLibrary::with_albums(ALBUMS),
        &empty_copy(),
        albums_settings(),
    );

    assert_eq!(link(&runtime), Some(ServerLink::Connected));
    assert_eq!(album_ids(&runtime).len(), ALBUMS);
}

#[test]
fn the_same_library_is_not_drawn_again() {
    let copy = copy_of(FakeLibrary::with_albums(ALBUMS), albums_settings());
    let (mut runtime, executor, connector) =
        open_held(FakeLibrary::with_albums(ALBUMS), &copy, albums_settings());
    let shown = albums_list(&runtime).map(|list| list.revision);

    connect(&mut runtime, &executor);

    assert_ne!(connector.library.album_requests().len(), 0);
    assert_eq!(albums_list(&runtime).map(|list| list.revision), shown);
}

#[test]
fn what_changed_on_the_server_appears_and_is_kept() {
    let copy = copy_of(FakeLibrary::with_albums(ALBUMS), albums_settings());

    let (runtime, ..) = open(
        FakeLibrary::with_albums(ALBUMS + 1),
        &copy,
        albums_settings(),
    );
    assert_eq!(album_ids(&runtime).len(), ALBUMS + 1);

    let (runtime, ..) = open(
        FakeLibrary::with_albums(ALBUMS - 1),
        &copy,
        albums_settings(),
    );
    assert_eq!(album_ids(&runtime).len(), ALBUMS - 1);
    assert_eq!(
        kept(&copy)
            .load(None, AlbumSort::Title)
            .albums
            .map(|albums| albums.len()),
        Some(ALBUMS - 1)
    );
}

#[test]
fn new_albums_above_do_not_move_the_one_being_looked_at() {
    let last = ALBUMS - 1;
    let titles = AlbumListType::from(AlbumSort::Title);
    let before: Vec<usize> = (0..ALBUMS - 10).collect();
    let after: Vec<usize> = (ALBUMS - 10..=last).chain(0..ALBUMS - 10).collect();
    let copy = copy_of(
        FakeLibrary::with_albums(ALBUMS).with_album_orders(vec![(titles.clone(), before)]),
        albums_settings(),
    );
    let (mut runtime, executor, _connector) = open_held(
        FakeLibrary::with_albums(ALBUMS).with_album_orders(vec![(titles, after)]),
        &copy,
        albums_settings(),
    );
    let Some(key) = albums_scroll_key(&runtime) else {
        unreachable!("the albums are shown");
    };
    wheel(&mut runtime, WHEEL_STEP);
    settle(&mut runtime);
    let (columns, height) = albums_list(&runtime)
        .and_then(|list| list.rows.get())
        .map_or((0, 0.0), |rows| (rows.columns, rows.height));
    let offset = scroll_y(&runtime, &key);
    assert!(offset > 0.0);
    let first = first_shown(&runtime, offset, columns, height);

    connect(&mut runtime, &executor);

    let offset_after = scroll_y(&runtime, &key);
    assert!(offset_after > offset);
    let ids = album_ids(&runtime);
    let row = ids
        .iter()
        .position(|id| *id == first)
        .map(|at| at / columns);
    assert_eq!(
        row,
        Some(hidden_rows(offset_after, height)),
        "the row that was first is still the first"
    );
}

fn hidden_rows(offset: f64, height: f32) -> usize {
    (1..=u16::MAX)
        .take_while(|rows| f64::from(*rows) * f64::from(height) <= offset)
        .count()
}

fn first_shown(runtime: &Runtime<Shell>, offset: f64, columns: usize, height: f32) -> String {
    let row = hidden_rows(offset, height);
    album_ids(runtime).swap_remove(row * columns)
}

#[test]
fn without_the_server_the_library_stays_and_loom_keeps_trying() {
    let copy = copy_of(FakeLibrary::with_albums(ALBUMS), albums_settings());
    let (mut runtime, executor, connector) =
        open_held(FakeLibrary::with_albums(ALBUMS), &copy, albums_settings());
    connector.library.set_unreachable(true);

    connect(&mut runtime, &executor);

    assert_eq!(link(&runtime), Some(ServerLink::Unreachable));
    assert_eq!(album_ids(&runtime).len(), ALBUMS);
    assert!(runtime.presented(CONNECTION_ENTRY_ID).is_some());
    assert_eq!(
        runtime
            .state
            .notice
            .as_ref()
            .map(|notice| notice.message.as_str()),
        Some(KEPT_LIBRARY_NOTICE)
    );

    connector.library.set_unreachable(false);
    executor.advance(REACH_INTERVAL);
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    assert_eq!(link(&runtime), Some(ServerLink::Connected));
    assert!(runtime.presented(CONNECTION_ENTRY_ID).is_none());
    assert_ne!(connector.library.album_requests().len(), 0);
}

#[test]
fn the_connection_entry_tries_again_at_once() {
    let copy = copy_of(FakeLibrary::with_albums(ALBUMS), albums_settings());
    let (mut runtime, executor, connector) =
        open_held(FakeLibrary::with_albums(ALBUMS), &copy, albums_settings());
    connector.library.set_unreachable(true);
    connect(&mut runtime, &executor);
    connector.library.set_unreachable(false);

    click(&mut runtime, CONNECTION_ENTRY_ID);
    pump(&mut runtime, &executor);

    assert_eq!(link(&runtime), Some(ServerLink::Connected));
}

#[test]
fn a_password_that_no_longer_works_is_an_error() {
    let copy = copy_of(FakeLibrary::with_albums(ALBUMS), albums_settings());
    let (mut runtime, executor, connector) =
        open_held(FakeLibrary::with_albums(ALBUMS), &copy, albums_settings());
    connector.library.reject_the_password();

    connect(&mut runtime, &executor);

    assert_eq!(failure(&runtime), Some(ConnectError::WrongCredentials));
}

#[test]
fn without_the_server_and_without_a_copy_there_is_an_error() {
    let library = FakeLibrary::with_albums(ALBUMS);
    library.set_unreachable(true);

    let (runtime, ..) = open(library, &empty_copy(), albums_settings());

    assert_eq!(failure(&runtime), Some(ConnectError::Unreachable));
}

#[test]
fn albums_kept_in_another_order_are_not_enough_to_open_without_the_server() {
    let copy = copy_of(FakeLibrary::with_albums(ALBUMS), albums_settings());
    let library = FakeLibrary::with_albums(ALBUMS);
    library.set_unreachable(true);

    let (runtime, ..) = open(
        library,
        &copy,
        Settings {
            album_sort: AlbumSort::MostPlayed,
            ..albums_settings()
        },
    );

    assert_eq!(failure(&runtime), Some(ConnectError::Unreachable));
}

#[test]
fn signing_out_deletes_the_copy() {
    let copy = empty_copy();
    let (mut runtime, executor, _connector) =
        open(FakeLibrary::with_albums(ALBUMS), &copy, albums_settings());
    assert!(kept(&copy).has_albums(None));

    runtime.update(|shell, _| shell.sign_out());
    pump(&mut runtime, &executor);

    assert!(!kept(&copy).has_albums(None));
}

#[test]
fn each_music_folder_has_its_own_copy() {
    let copy = empty_copy();
    let (mut runtime, executor, _connector) =
        open(FakeLibrary::with_music_folders(), &copy, albums_settings());
    let everything = album_ids(&runtime).len();
    let audiobooks = MusicFolderId::try_from(AUDIOBOOKS_FOLDER).ok();

    runtime.update({
        let audiobooks = audiobooks.clone();
        move |shell, _| shell.choose_music_folder(audiobooks)
    });
    pump(&mut runtime, &executor);

    let count = |folder| {
        kept(&copy)
            .load(folder, AlbumSort::Title)
            .albums
            .map(|albums| albums.len())
    };
    assert_eq!(count(None), Some(everything));
    assert_eq!(count(audiobooks), Some(album_ids(&runtime).len()));
    assert_ne!(count(None), Some(album_ids(&runtime).len()));
}

#[test]
fn choosing_a_folder_during_the_first_load_does_not_mix_them() {
    let copy = empty_copy();
    let connector = Arc::new(
        FakeConnector::with_library(FakeLibrary::with_music_folders()).with_copy(Arc::clone(&copy)),
    );
    let connection = Arc::clone(&connector) as Arc<dyn ServerConnector>;
    let Some((mut runtime, executor)) = library_runtime(connection, albums_settings()) else {
        unreachable!("the test setup is available");
    };
    executor.hold(ALBUM_PAGE_TASK);
    pump(&mut runtime, &executor);
    assert_eq!(
        albums_list(&runtime).map(|list| list.load),
        Some(AlbumLoad::Loading)
    );
    let requests = connector.library.album_requests().len();

    let audiobooks = MusicFolderId::try_from(AUDIOBOOKS_FOLDER).ok();
    runtime.update(move |shell, _| shell.choose_music_folder(audiobooks));
    connect(&mut runtime, &executor);

    assert!(connector.library.album_requests().len() > requests + 1);
    assert_eq!(kept(&copy).load(None, AlbumSort::Title).albums, None);
}

#[test]
fn the_album_of_the_day_does_not_change_when_loom_opens_again() {
    let orders = |random: usize| {
        vec![
            (AlbumListType::from(HomeShelf::Starred), Vec::new()),
            (AlbumListType::from(HomeShelf::HighestRated), Vec::new()),
            (AlbumListType::from(HomeShelf::Random), vec![random]),
        ]
    };
    let library = |random| FakeLibrary::with_albums(ALBUMS).with_album_orders(orders(random));
    let copy = copy_of(library(3), home_settings());

    let (mut runtime, executor, _connector) = open_held(library(7), &copy, home_settings());
    assert_eq!(featured(&runtime).as_deref(), Some("album-3"));
    assert_eq!(random_picks(&runtime), ["album-3"]);
    connect(&mut runtime, &executor);
    assert_eq!(featured(&runtime).as_deref(), Some("album-3"));
    assert_eq!(random_picks(&runtime), ["album-3"]);

    runtime.update(|shell, _| shell.refresh_library());
    pump(&mut runtime, &executor);
    assert_eq!(featured(&runtime).as_deref(), Some("album-3"));
    assert_eq!(random_picks(&runtime), ["album-7"]);
}

fn featured(runtime: &Runtime<Shell>) -> Option<String> {
    Some(browser(runtime)?.home.featured_id()?.to_string())
}

fn random_picks(runtime: &Runtime<Shell>) -> Vec<String> {
    browser(runtime).map_or_else(Vec::new, |browser| {
        browser.home.shelf_ids(HomeShelf::Random)
    })
}

#[test]
fn a_new_favorite_is_kept_before_asking_the_server_again() {
    let copy = empty_copy();
    let (mut runtime, executor, _connector) =
        open(FakeLibrary::with_albums(ALBUMS), &copy, albums_settings());
    let Ok(album) = AlbumId::try_from("album-1") else {
        unreachable!("the identifier is valid");
    };
    let before = favorite_in(&copy, &album);

    runtime.update({
        let album = album.clone();
        move |shell, _| {
            if let (Some(owner), Some(before)) = (shell.browser().map(|it| it.id), before) {
                shell.toggle_favorite(owner, &StarTarget::Album(album), before);
            }
        }
    });
    pump(&mut runtime, &executor);

    assert!(before.is_some());
    assert_eq!(favorite_in(&copy, &album), before.map(|before| !before));
}

fn favorite_in(copy: &Copy, album: &AlbumId) -> Option<loom_domain::Favorite> {
    kept(copy)
        .load(None, AlbumSort::Title)
        .albums?
        .into_iter()
        .find(|kept| kept.id == *album)
        .map(|kept| kept.favorite)
}

#[test]
fn the_rows_of_listen_now_do_not_move_when_the_server_answers() {
    let copy = copy_of(FakeLibrary::with_albums(ALBUMS), home_settings());
    let (mut runtime, executor, _connector) =
        open_held(FakeLibrary::with_albums(ALBUMS), &copy, home_settings());
    let before = row_top(&runtime);
    assert!(before.is_some());
    assert_eq!(made_for_you(&runtime), 0);

    connect(&mut runtime, &executor);

    assert_ne!(made_for_you(&runtime), 0);
    assert_eq!(row_top(&runtime), before);
}

#[test]
fn without_the_server_there_is_no_gap_for_the_mixes() {
    let copy = copy_of(FakeLibrary::with_albums(ALBUMS), home_settings());
    let (mut runtime, executor, connector) =
        open_held(FakeLibrary::with_albums(ALBUMS), &copy, home_settings());
    assert!(runtime.presented(FIRST_MIX).is_some());
    connector.library.set_unreachable(true);

    connect(&mut runtime, &executor);

    assert!(runtime.presented(FIRST_MIX).is_none());
}

#[test]
fn the_covers_come_back_with_the_server() {
    let copy = copy_of(FakeLibrary::with_albums(ALBUMS), albums_settings());
    let library = FakeLibrary::with_albums(ALBUMS);
    library.set_unreachable(true);
    let (mut runtime, executor, connector) = open_held(library, &copy, albums_settings());
    connect(&mut runtime, &executor);
    assert_eq!(covers_shown(&runtime), 0);
    connector.library.set_unreachable(false);

    click(&mut runtime, CONNECTION_ENTRY_ID);
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    assert_ne!(covers_shown(&runtime), 0);
}

#[test]
fn the_covers_of_the_last_time_do_not_need_the_server() {
    let covers = TemporaryCovers::default();
    let copy = empty_copy();
    let opened = |library| {
        let connector = FakeConnector::with_library(library)
            .with_copy(Arc::clone(&copy))
            .with_artwork(covers.open());
        open_connector(connector, albums_settings())
    };
    let (mut runtime, executor, _) = opened(FakeLibrary::with_albums(ALBUMS));
    connect(&mut runtime, &executor);
    let before = covers_shown(&runtime);
    assert_ne!(before, 0);
    drop(runtime);
    let library = FakeLibrary::with_albums(ALBUMS);
    library.set_unreachable(true);

    let (mut runtime, executor, _) = opened(library);

    assert_eq!(covers_shown(&runtime), before);
    connect(&mut runtime, &executor);
    assert_eq!(covers_shown(&runtime), before);
}

#[test]
fn listen_now_takes_the_color_of_its_cover_before_the_server_answers() {
    let copy = copy_of(FakeLibrary::with_albums(ALBUMS), home_settings());

    let (runtime, ..) = open_held(FakeLibrary::with_albums(ALBUMS), &copy, home_settings());

    let tint = browser(&runtime).and_then(|browser| {
        let cover = browser.home.featured_cover()?;
        Some(browser.covers.tint(cover))
    });
    assert!(tint.is_some_and(|tint| !matches!(tint, CoverTint::Pending)));
}

fn covers_shown(runtime: &Runtime<Shell>) -> usize {
    browser(runtime).map_or(0, |browser| browser.covers.ready().count())
}

fn row_top(runtime: &Runtime<Shell>) -> Option<f32> {
    runtime
        .presented(FIRST_RECENTLY_ADDED)
        .map(|(rect, _)| rect[1])
}

fn made_for_you(runtime: &Runtime<Shell>) -> usize {
    browser(runtime).map_or(0, |browser| browser.home.mix_count())
}
