use loom_domain::{CoverArtId, PlaylistId, Settings};
use rune::Runtime;

use super::super::COVER_AREA;
use crate::CoverArea;
use crate::PlaylistCovers;
use crate::fixtures::{FakeConnector, FakeLibrary};
use crate::shell::Shell;
use crate::shell::cover_thumb::COVER_KEY;
use crate::shell::playlist_mosaic::{TILE_KEY_PREFIX, TILES};
use crate::shell::test_support::{library_runtime, open_library, pump, require_fixture, settle};

const PHOTO: &[u8] = include_bytes!("../../../../tests/fixtures/cover_colors/alpha.png");

fn playlist(index: usize) -> PlaylistId {
    require_fixture(PlaylistId::try_from(format!("playlist-{index}")).ok())
}

fn song_cover(playlist: usize, song: usize) -> CoverArtId {
    require_fixture(CoverArtId::try_from(format!("playlist-{playlist}-track-cover-{song}")).ok())
}

fn tile(position: usize, cover: &CoverArtId) -> String {
    format!("{TILE_KEY_PREFIX}-{position}-{cover}")
}

fn tiles(runtime: &Runtime<Shell>) -> Vec<String> {
    runtime
        .elements()
        .into_iter()
        .filter_map(|element| element.key)
        .filter(|key| key.starts_with(TILE_KEY_PREFIX))
        .collect()
}

fn mosaic_of(index: usize, first: usize) -> Vec<String> {
    (0..TILES)
        .map(|position| tile(position, &song_cover(index, first + position)))
        .collect()
}

fn shows_one_cover(runtime: &Runtime<Shell>, cover: &CoverArtId) -> bool {
    let key = format!("{COVER_KEY}-{cover}");
    runtime
        .elements()
        .iter()
        .any(|element| element.key.as_deref() == Some(key.as_str()))
}

#[test]
fn a_playlist_without_a_picture_shows_the_covers_of_its_songs() {
    let (runtime, _, _) = require_fixture(open_library(
        FakeLibrary::default().with_playlist_mosaic(),
        Settings::default(),
    ));

    assert_eq!(tiles(&runtime), mosaic_of(0, 0));
    assert!(shows_one_cover(&runtime, &song_cover(1, 0)));
    let browser = require_fixture(runtime.state.browser());
    let area = CoverArea::owned(COVER_AREA, browser.id.value());
    for song in 0..TILES {
        assert!(browser.covers.shows_cover(area, &song_cover(0, song)));
    }
}

#[test]
fn a_playlist_with_a_picture_never_asks_for_its_songs() {
    let (runtime, _, _) = require_fixture(open_library(
        FakeLibrary::default().with_playlist_covers(),
        Settings::default(),
    ));

    assert_eq!(tiles(&runtime), Vec::<String>::new());
    let browser = require_fixture(runtime.state.browser());
    assert!(browser.playlists.mosaics.is_empty());
}

#[test]
fn the_photo_the_listener_chose_wins_over_the_covers_of_the_songs() {
    let connector = FakeConnector::with_library(FakeLibrary::default().with_playlist_mosaic());
    assert!(connector.playlist_covers.save(&playlist(0), PHOTO).is_ok());
    let (mut runtime, executor) = require_fixture(library_runtime(
        std::sync::Arc::new(connector),
        Settings::default(),
    ));
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    assert_eq!(tiles(&runtime), Vec::<String>::new());
    assert!(shows_one_cover(&runtime, &song_cover(1, 0)));
}

#[test]
fn the_covers_follow_the_songs_of_the_playlist() {
    let (mut runtime, executor, _) = require_fixture(open_library(
        FakeLibrary::default().with_playlist_mosaic(),
        Settings::default(),
    ));

    runtime.update(|shell, _| shell.remove_from_playlist(playlist(0), 0));
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    assert_eq!(tiles(&runtime), mosaic_of(0, 1));
}
