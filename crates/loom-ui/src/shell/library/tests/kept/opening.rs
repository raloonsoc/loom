use rune::Runtime;

use super::{browser, connect, copy_of, home_settings, kept, open, open_held};
use crate::fixtures::{FakeLibrary, songs_by};
use crate::shell::Shell;
use crate::shell::playlist_mosaic::{TILE_KEY_PREFIX, TILES};
use crate::shell::sidebar::LibraryView;

const ALBUMS: usize = 40;
const ARTISTS: usize = 20;
const MORE_ARTISTS: usize = 30;
const FIRST_MIX: &str = "home-mix-0";
const FIRST_RECENTLY_ADDED: &str = "home-recently-added-0";
const OFFERED: [LibraryView; 3] = [
    LibraryView::Folders,
    LibraryView::Radio,
    LibraryView::Podcasts,
];

fn library() -> FakeLibrary {
    by(ARTISTS)
}

fn by(artists: usize) -> FakeLibrary {
    FakeLibrary::with_albums(ALBUMS).with_song_catalog(songs_by(artists))
}

fn row_top(runtime: &Runtime<Shell>) -> Option<f32> {
    runtime
        .presented(FIRST_RECENTLY_ADDED)
        .map(|(rect, _)| rect[1])
}

fn made_for_you(runtime: &Runtime<Shell>) -> usize {
    browser(runtime).map_or(0, |browser| browser.home.mix_count())
}

fn entries(runtime: &Runtime<Shell>) -> Vec<LibraryView> {
    OFFERED
        .into_iter()
        .filter(|view| runtime.find(view.entry_id()).is_some())
        .collect()
}

fn tiles(runtime: &Runtime<Shell>) -> Vec<String> {
    runtime
        .elements()
        .into_iter()
        .filter_map(|element| element.key)
        .filter(|key| key.starts_with(TILE_KEY_PREFIX))
        .collect()
}

#[test]
fn the_sidebar_is_whole_before_the_server_answers() {
    let copy = copy_of(library(), home_settings());
    let (mut runtime, executor, _) = open_held(library(), &copy, home_settings());

    assert_eq!(entries(&runtime), OFFERED);

    connect(&mut runtime, &executor);
    assert_eq!(entries(&runtime), OFFERED);
}

#[test]
fn what_the_server_no_longer_offers_leaves_the_sidebar_and_does_not_come_back() {
    let copy = copy_of(library(), home_settings());
    let left = [LibraryView::Folders, LibraryView::Podcasts];

    let (runtime, ..) = open(FakeLibrary::without_radio(), &copy, home_settings());
    assert_eq!(entries(&runtime), left);
    drop(runtime);

    let (runtime, ..) = open_held(FakeLibrary::without_radio(), &copy, home_settings());
    assert_eq!(entries(&runtime), left);
}

#[test]
fn without_the_server_the_sidebar_stays_whole() {
    let copy = copy_of(library(), home_settings());
    let (mut runtime, executor, connector) = open_held(library(), &copy, home_settings());
    connector.library.set_unreachable(true);

    connect(&mut runtime, &executor);

    assert_eq!(entries(&runtime), OFFERED);
}

#[test]
fn the_covers_of_a_playlist_without_a_picture_do_not_wait_for_the_server() {
    let pictured = || library().with_playlist_mosaic();
    let copy = copy_of(pictured(), home_settings());
    let (mut runtime, executor, _) = open_held(pictured(), &copy, home_settings());
    let before = tiles(&runtime);

    assert_eq!(before.len(), TILES);

    connect(&mut runtime, &executor);
    assert_eq!(tiles(&runtime), before);
}

#[test]
fn the_mixes_do_not_wait_for_the_server_and_nothing_moves_when_it_answers() {
    let copy = copy_of(library(), home_settings());
    let (mut runtime, executor, _) = open_held(library(), &copy, home_settings());
    let mixes = made_for_you(&runtime);
    let below = row_top(&runtime);

    assert_ne!(mixes, 0);
    assert!(below.is_some());

    connect(&mut runtime, &executor);
    assert_eq!(made_for_you(&runtime), mixes);
    assert_eq!(row_top(&runtime), below);
}

#[test]
fn without_the_server_the_mixes_stay() {
    let copy = copy_of(library(), home_settings());
    let (mut runtime, executor, connector) = open_held(library(), &copy, home_settings());
    let mixes = made_for_you(&runtime);
    connector.library.set_unreachable(true);

    connect(&mut runtime, &executor);

    assert_ne!(mixes, 0);
    assert_eq!(made_for_you(&runtime), mixes);
    assert!(runtime.presented(FIRST_MIX).is_some());
}

#[test]
fn without_the_server_nor_songs_there_is_no_gap_for_the_mixes() {
    let unlisted = || library().with_song_catalog(Vec::new());
    let copy = copy_of(unlisted(), home_settings());
    let (mut runtime, executor, connector) = open_held(unlisted(), &copy, home_settings());
    assert_eq!(made_for_you(&runtime), 0);
    assert!(runtime.presented(FIRST_MIX).is_some());
    connector.library.set_unreachable(true);

    connect(&mut runtime, &executor);

    assert!(runtime.presented(FIRST_MIX).is_none());
}

#[test]
fn the_songs_are_listed_again_after_showing_the_mixes_of_the_last_time() {
    let copy = copy_of(library(), home_settings());
    let songs = || {
        kept(&copy)
            .load_songs(None)
            .catalog
            .map_or(0, |songs| songs.len())
    };
    let before = songs();

    let opened = open(by(MORE_ARTISTS), &copy, home_settings());

    assert_ne!(before, 0);
    assert!(songs() > before);
    drop(opened);
}
