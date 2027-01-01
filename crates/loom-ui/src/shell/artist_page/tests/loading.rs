use std::sync::Arc;

use loom_domain::{ArtistId, ArtistInfo};
use rune::Runtime;

use super::super::header::TITLE_ID;
use super::super::load::{DETAIL_TASK, INFO_TASK, TOP_SONGS_TASK};
use super::super::sections::ArtistSection;
use super::{
    ARTIST, ArtistState, SECOND_ARTIST, artist_page_id, artist_settings, browser, open_artist,
    page, sections,
};
use crate::MusicLibrary;
use crate::ServerConnector;
use crate::background::Change;
use crate::background::manual::ManualExecutor;
use crate::fixtures::{ARTIST_BIOGRAPHY, FakeConnector, FakeLibrary};
use crate::shell::Shell;
use crate::shell::test_support::{click, library_runtime, pump, require_fixture, settle};
use crate::shell::title_bar::REFRESH_ID;

const UNLISTED_ARTIST: &str = "artist-900";

fn manual_library(
    library: FakeLibrary,
) -> Option<(Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>)> {
    let connector = Arc::new(FakeConnector::with_library(library));
    let connection: Arc<dyn ServerConnector> = Arc::clone(&connector) as Arc<dyn ServerConnector>;
    let (runtime, executor) = library_runtime(connection, artist_settings())?;
    Some((runtime, executor, connector))
}

#[test]
fn a_late_reply_of_the_previous_artist_does_not_change_the_current_one() {
    let Some((mut runtime, executor, connector)) = manual_library(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let first = require_fixture(ArtistId::try_from(ARTIST).ok());
    let second = require_fixture(ArtistId::try_from(SECOND_ARTIST).ok());
    let owner = require_fixture(browser(&runtime).map(|browser| browser.id));

    executor.hold(DETAIL_TASK);
    runtime.update(|shell, _| shell.open_artist(first.clone()));
    runtime.frame(0.0);
    let old_page = require_fixture(artist_page_id(&runtime));
    runtime.update(|shell, _| shell.open_artist(second.clone()));
    runtime.frame(0.0);
    let current_page = require_fixture(artist_page_id(&runtime));
    assert_ne!(old_page, current_page);
    executor.release();
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    assert_eq!(
        page(&runtime).map(|page| page.title.as_deref()),
        Some(Some("Artist 1"))
    );
    assert!(page(&runtime).is_some_and(|page| !page.top_songs.is_empty()));

    runtime.update(|shell, _| shell.open_artist(first.clone()));
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(
        page(&runtime).map(|page| page.artist.clone()),
        Some(first.clone())
    );
    let reopened = require_fixture(artist_page_id(&runtime));
    assert_ne!(reopened, old_page);

    let mut stale_detail = require_fixture(connector.library.artist(&first).ok());
    stale_detail.artist.name = "Stale Artist".to_owned();
    let stale_info = ArtistInfo {
        biography: Some("Stale biography".to_owned()),
        ..ArtistInfo::default()
    };
    runtime.update(|shell, _| {
        assert_eq!(
            shell.apply_artist_detail(owner, old_page, &first, Ok(stale_detail)),
            Change::Silent
        );
        assert_eq!(
            shell.apply_artist_info(owner, old_page, &first, Ok(stale_info)),
            Change::Silent
        );
        assert_eq!(
            shell.apply_artist_top_songs(owner, old_page, Ok(Vec::new())),
            Change::Silent
        );
    });
    runtime.frame(0.0);

    let Some(current) = page(&runtime) else {
        unreachable!("the current artist page stays open");
    };
    assert_eq!(current.id, reopened);
    assert_eq!(current.artist, first);
    assert_eq!(current.title.as_deref(), Some("Artist 0"));
    assert!(matches!(&current.state, ArtistState::Ready(detail) if detail.artist.id == first));
    assert_eq!(current.info.biography.as_deref(), Some(ARTIST_BIOGRAPHY));
    assert!(!current.top_songs.is_empty());
}

#[test]
fn the_artist_details_and_top_songs_load_independently() {
    let Some((mut runtime, executor, _connector)) = manual_library(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let artist = require_fixture(ArtistId::try_from(ARTIST).ok());

    executor.hold(INFO_TASK);
    runtime.update(|shell, _| shell.open_artist(artist.clone()));
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(
        sections(&runtime),
        [ArtistSection::TopSongs, ArtistSection::Albums]
    );
    assert!(runtime.find("artist-section-biography").is_none());
    assert!(runtime.find("artist-section-similar-artists").is_none());
    assert!(runtime.find("artist-section-top-songs").is_some());

    executor.release();
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(
        sections(&runtime),
        [
            ArtistSection::TopSongs,
            ArtistSection::Albums,
            ArtistSection::SimilarArtists,
            ArtistSection::Biography,
        ]
    );
}

#[test]
fn top_songs_arrive_without_blocking_the_rest_of_the_page() {
    let Some((mut runtime, executor, _connector)) = manual_library(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let artist = require_fixture(ArtistId::try_from(ARTIST).ok());

    executor.hold(TOP_SONGS_TASK);
    runtime.update(|shell, _| shell.open_artist(artist));
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(
        sections(&runtime),
        [
            ArtistSection::Albums,
            ArtistSection::SimilarArtists,
            ArtistSection::Biography,
        ]
    );
    assert!(runtime.find("artist-section-top-songs").is_none());

    executor.release();
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert!(sections(&runtime).contains(&ArtistSection::TopSongs));
    assert!(runtime.find("artist-section-top-songs").is_some());
}

#[test]
fn the_page_names_a_listed_artist_before_it_loads() {
    let Some((mut runtime, executor, _connector)) = manual_library(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let artist = require_fixture(ArtistId::try_from(ARTIST).ok());

    executor.hold(DETAIL_TASK);
    runtime.update(|shell, _| shell.open_artist(artist));
    runtime.frame(0.0);
    let breadcrumb = require_fixture(runtime.state.breadcrumb());
    assert_eq!(breadcrumb.root, "Albums");
    assert_eq!(breadcrumb.leaf.as_deref(), Some("Artist 0"));
    assert!(runtime.find(TITLE_ID).is_some());

    executor.release();
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let breadcrumb = require_fixture(runtime.state.breadcrumb());
    assert_eq!(breadcrumb.leaf.as_deref(), Some("Artist 0"));
    assert!(runtime.find(TITLE_ID).is_some());
}

#[test]
fn an_unknown_artist_that_fails_to_load_shows_no_title() {
    let Some((mut runtime, executor, _connector)) = manual_library(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let missing = require_fixture(ArtistId::try_from(UNLISTED_ARTIST).ok());

    runtime.update(|shell, _| shell.open_artist(missing));
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    let Some(page) = page(&runtime) else {
        unreachable!("the failed artist page stays open");
    };
    assert!(matches!(page.state, ArtistState::Failed));
    assert!(page.title.is_none());
    assert_eq!(runtime.state.breadcrumb().and_then(|b| b.leaf), None);
}

#[test]
fn the_refresh_button_reloads_the_open_artist() {
    let Some((mut runtime, executor, _connector)) = open_artist(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    let before = executor.pending();
    let page_id = require_fixture(artist_page_id(&runtime));
    click(&mut runtime, REFRESH_ID);
    assert!(
        executor.pending() > before,
        "the refresh queues new artist loads"
    );
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(artist_page_id(&runtime), Some(page_id));
    assert_eq!(
        page(&runtime).map(|page| page.title.as_deref()),
        Some(Some("Artist 0"))
    );
    assert_eq!(
        sections(&runtime),
        [
            ArtistSection::TopSongs,
            ArtistSection::Albums,
            ArtistSection::SimilarArtists,
            ArtistSection::Biography,
        ]
    );
}
