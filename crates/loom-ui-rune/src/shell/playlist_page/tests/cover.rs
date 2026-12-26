use std::sync::atomic::{AtomicU64, Ordering};

use loom_domain::{CoverArtId, PlaylistId, Track};
use rune::FileDialogKind;

use super::super::cover::{COVER_ID, REMOVE_PHOTO_ID, mosaic_covers};
use super::{open_default, open_page};
use crate::PlaylistCovers;
use crate::ServerConnector;
use crate::fixtures::FakeLibrary;
use crate::shell::test_support::{click, pump, require_fixture, settle};

const LONG_PLAYLIST: usize = 0;
const PNG_IMAGE: &[u8] =
    include_bytes!("../../../../../loom-ui/tests/fixtures/cover_colors/alpha.png");
const NOT_AN_IMAGE: &[u8] = b"just some text";
const TEMPORARY_PREFIX: &str = "loom-playlist-photo";

fn playlist() -> PlaylistId {
    require_fixture(PlaylistId::try_from("playlist-0").ok())
}

fn has_custom(runtime: &rune::Runtime<crate::Shell>) -> bool {
    runtime
        .state
        .custom_covers
        .as_ref()
        .is_some_and(|covers| covers.has_custom(&playlist()))
}

fn saved(connector: &crate::fixtures::FakeConnector) -> Option<Vec<u8>> {
    connector.playlist_covers.saved(&playlist())
}

fn apply(runtime: &mut rune::Runtime<crate::Shell>, bytes: &[u8]) {
    let id = playlist();
    let bytes = bytes.to_vec();
    runtime.update(move |shell, _| shell.apply_playlist_cover(id, bytes));
}

fn temporary_file(content: &[u8]) -> Option<std::path::PathBuf> {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let path = std::env::temp_dir().join(format!(
        "{TEMPORARY_PREFIX}-{}-{}.png",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::write(&path, content).ok()?;
    Some(path)
}

#[test]
fn a_chosen_image_is_saved_and_shown() {
    let (mut runtime, executor, connector) = open_default();
    open_page(&mut runtime, &executor, LONG_PLAYLIST);
    assert!(runtime.find(REMOVE_PHOTO_ID).is_none());

    apply(&mut runtime, PNG_IMAGE);
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    assert!(has_custom(&runtime));
    assert!(runtime.find(REMOVE_PHOTO_ID).is_some());
    assert_eq!(saved(&connector).as_deref(), Some(PNG_IMAGE));
}

#[test]
fn a_file_that_is_not_an_image_is_rejected_with_a_notice() {
    let (mut runtime, executor, connector) = open_default();
    open_page(&mut runtime, &executor, LONG_PLAYLIST);

    apply(&mut runtime, NOT_AN_IMAGE);
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    assert!(!has_custom(&runtime));
    assert_eq!(saved(&connector), None);
    assert_eq!(
        runtime
            .state
            .notice
            .as_ref()
            .map(|notice| notice.message.as_str()),
        Some("That file isn't a JPEG, PNG, GIF or WebP image.")
    );
}

#[test]
fn removing_the_photo_forgets_it() {
    let (mut runtime, executor, connector) = open_default();
    open_page(&mut runtime, &executor, LONG_PLAYLIST);
    apply(&mut runtime, PNG_IMAGE);
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    click(&mut runtime, REMOVE_PHOTO_ID);
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    assert!(!has_custom(&runtime));
    assert!(runtime.find(REMOVE_PHOTO_ID).is_none());
    assert_eq!(saved(&connector), None);
}

#[test]
fn a_saved_photo_shows_when_the_playlist_opens() {
    let connector = crate::fixtures::FakeConnector::default();
    let saved = connector.playlist_covers.save(&playlist(), PNG_IMAGE);
    assert!(saved.is_ok(), "the photo is saved first");
    let connection: std::sync::Arc<dyn crate::ServerConnector> = std::sync::Arc::new(connector);
    let (mut runtime, executor) = require_fixture(crate::shell::test_support::library_runtime(
        connection,
        loom_domain::Settings::default(),
    ));
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    open_page(&mut runtime, &executor, LONG_PLAYLIST);
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    assert!(has_custom(&runtime));
}

#[test]
fn choosing_a_file_reads_it_from_disk() {
    let (mut runtime, executor, connector) = open_default();
    open_page(&mut runtime, &executor, LONG_PLAYLIST);
    let path = require_fixture(temporary_file(PNG_IMAGE));
    let id = playlist();
    let chosen = path.clone();

    runtime.update(move |shell, _| shell.choose_playlist_cover(id, chosen));
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let removed = std::fs::remove_file(&path);

    assert!(removed.is_ok());
    assert_eq!(saved(&connector).as_deref(), Some(PNG_IMAGE));
}

#[test]
fn choosing_a_missing_file_is_rejected_with_a_notice() {
    let (mut runtime, executor, connector) = open_default();
    open_page(&mut runtime, &executor, LONG_PLAYLIST);
    let path = std::env::temp_dir().join("loom-playlist-photo-missing.png");
    let id = playlist();
    let chosen = path.clone();

    runtime.update(move |shell, _| shell.choose_playlist_cover(id, chosen));
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    assert!(!has_custom(&runtime));
    assert_eq!(saved(&connector), None);
    assert_eq!(
        runtime
            .state
            .notice
            .as_ref()
            .map(|notice| notice.message.as_str()),
        Some("Couldn't read that file.")
    );
}

#[test]
fn choosing_a_photo_through_the_file_dialog_saves_it() {
    let (mut runtime, executor, connector) = open_default();
    open_page(&mut runtime, &executor, LONG_PLAYLIST);
    let path = require_fixture(temporary_file(PNG_IMAGE));

    click(&mut runtime, COVER_ID);
    let (kind, title) = require_fixture(
        runtime
            .file_dialog()
            .map(|(kind, options)| (kind, options.title.clone())),
    );
    assert_eq!(kind, FileDialogKind::Open);
    assert_eq!(title, "Choose a playlist photo");
    assert!(runtime.resolve_file_dialog(Some(path.clone())).is_ok());
    runtime.frame(0.0);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let removed = std::fs::remove_file(&path);

    assert!(removed.is_ok());
    assert_eq!(saved(&connector).as_deref(), Some(PNG_IMAGE));
}

#[test]
fn a_photo_dialog_answer_after_a_server_switch_is_ignored() {
    let (mut runtime, executor, connector) = open_default();
    open_page(&mut runtime, &executor, LONG_PLAYLIST);
    let path = require_fixture(temporary_file(PNG_IMAGE));
    click(&mut runtime, COVER_ID);
    assert!(runtime.file_dialog().is_some());

    let second = std::sync::Arc::new(crate::fixtures::FakeConnector::default());
    let server = require_fixture(crate::fixtures::saved_server().ok());
    let session = require_fixture(second.resume(server).ok());
    runtime.update(move |shell, _| {
        crate::shell::library::open_session(
            shell,
            session,
            crate::shell::Page::Library(crate::shell::LibraryView::Albums),
            std::time::SystemTime::UNIX_EPOCH,
        );
    });
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert!(runtime.resolve_file_dialog(Some(path.clone())).is_ok());
    runtime.frame(0.0);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let removed = std::fs::remove_file(&path);

    assert!(removed.is_ok());
    assert_eq!(second.playlist_covers.saved(&playlist()), None);
    assert_eq!(saved(&connector), None);
}

#[test]
fn a_photo_dialog_answer_after_disconnecting_is_ignored() {
    let (mut runtime, executor, connector) = open_default();
    open_page(&mut runtime, &executor, LONG_PLAYLIST);
    let path = require_fixture(temporary_file(PNG_IMAGE));
    click(&mut runtime, COVER_ID);
    assert!(runtime.file_dialog().is_some());

    runtime.update(|shell, _| {
        shell.screen = crate::shell::Screen::Connect(Box::default());
    });
    settle(&mut runtime);
    assert!(runtime.resolve_file_dialog(Some(path.clone())).is_ok());
    runtime.frame(0.0);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let removed = std::fs::remove_file(&path);

    assert!(removed.is_ok());
    assert_eq!(saved(&connector), None);
}

fn track_with_cover(index: usize, cover: &str) -> Option<Track> {
    let mut track = FakeLibrary::playlist_track(0, index).ok()?;
    track.cover_art = CoverArtId::try_from(cover).ok();
    Some(track)
}

#[test]
fn the_mosaic_uses_the_first_four_different_covers() {
    let tracks = ["a", "a", "b", "c", "b", "d", "e"]
        .iter()
        .enumerate()
        .filter_map(|(index, cover)| track_with_cover(index, cover))
        .collect::<Vec<_>>();

    let covers = mosaic_covers(&tracks)
        .iter()
        .map(|cover| cover.as_ref().to_owned())
        .collect::<Vec<_>>();

    assert_eq!(covers, ["a", "b", "c", "d"]);
}

#[test]
fn tracks_without_covers_give_an_empty_mosaic() {
    let tracks = (0..3)
        .filter_map(|index| FakeLibrary::playlist_track(0, index).ok())
        .map(|mut track| {
            track.cover_art = None;
            track
        })
        .collect::<Vec<_>>();

    assert_eq!(mosaic_covers(&tracks), Vec::<CoverArtId>::new());
}
