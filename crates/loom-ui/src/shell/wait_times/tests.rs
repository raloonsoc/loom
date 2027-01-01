use std::time::{Duration, Instant};

use super::{Action, Failure, LONGEST_WAIT, Visit};
use crate::fixtures::FakeLibrary;

const ANSWER_TIME: Duration = Duration::from_millis(250);
const UNMISTAKABLE_ANSWER_TIME: Duration = Duration::from_secs(2);
const SHORT_PATIENCE: Duration = Duration::from_millis(20);
const FEW_ALBUMS: usize = 20;
const PAGES_OF_ALBUMS: u32 = 3;
const ALBUMS_IN_THREE_PAGES: usize = 1_200;

fn slow_library(albums: usize) -> FakeLibrary {
    FakeLibrary::with_albums(albums).with_answer_time(ANSWER_TIME)
}

#[test]
fn what_is_asked_of_a_slow_server_takes_at_least_its_time() -> Result<(), Failure> {
    let library = slow_library(FEW_ALBUMS).with_playlist_covers();
    let mut visit = Visit::begin(library, LONGEST_WAIT)?;
    visit.walk()?;
    for action in [
        Action::OpenLoom,
        Action::AlbumSongs,
        Action::Playlist,
        Action::Search,
    ] {
        let waited = visit.waited(action).ok_or("the wait was measured")?;
        assert!(waited >= ANSWER_TIME, "{} took {waited:?}", action.name());
    }
    Ok(())
}

#[test]
fn every_page_of_albums_adds_its_own_wait() -> Result<(), Failure> {
    let visit = Visit::begin(slow_library(ALBUMS_IN_THREE_PAGES), LONGEST_WAIT)?;
    let waited = visit
        .waited(Action::LoadAlbums)
        .ok_or("the wait was measured")?;
    assert!(waited >= ANSWER_TIME * PAGES_OF_ALBUMS, "took {waited:?}");
    Ok(())
}

#[test]
fn every_action_is_measured_once() -> Result<(), Failure> {
    let mut visit = Visit::begin(FakeLibrary::with_albums(FEW_ALBUMS), LONGEST_WAIT)?;
    visit.walk()?;
    visit.open_again(FakeLibrary::with_albums(FEW_ALBUMS))?;
    let measured: Vec<Action> = visit.waits.iter().map(|(action, _)| *action).collect();
    assert_eq!(measured.len(), Action::ALL.len());
    for action in Action::ALL {
        assert!(measured.contains(&action), "{}", action.name());
    }
    Ok(())
}

#[test]
fn opening_loom_again_does_not_wait_for_the_server() -> Result<(), Failure> {
    let library = || FakeLibrary::with_albums(ALBUMS_IN_THREE_PAGES).with_listed_songs();
    let mut visit = Visit::begin(library(), LONGEST_WAIT)?;
    visit.walk()?;
    visit.open_again(library().with_answer_time(UNMISTAKABLE_ANSWER_TIME))?;
    for action in [
        Action::OpenLoomAgain,
        Action::ShowCoversAgain,
        Action::LoadAlbumsAgain,
        Action::AlbumNeverOpened,
    ] {
        let waited = visit.waited(action).ok_or("the wait was measured")?;
        assert!(
            waited < UNMISTAKABLE_ANSWER_TIME,
            "{} took {waited:?}",
            action.name()
        );
    }
    Ok(())
}

#[test]
fn what_was_open_before_does_not_wait_for_the_server() -> Result<(), Failure> {
    let library = FakeLibrary::with_albums(FEW_ALBUMS)
        .with_playlist_covers()
        .with_answer_time(UNMISTAKABLE_ANSWER_TIME);
    let mut visit = Visit::begin(library, LONGEST_WAIT)?;
    visit.walk()?;
    for action in [
        Action::AlbumName,
        Action::AlbumNameAgain,
        Action::AlbumSongsAgain,
        Action::PlaylistAgain,
    ] {
        let waited = visit.waited(action).ok_or("the wait was measured")?;
        assert!(
            waited < UNMISTAKABLE_ANSWER_TIME,
            "{} took {waited:?}",
            action.name()
        );
    }
    Ok(())
}

#[test]
fn something_that_never_appears_is_an_error() -> Result<(), Failure> {
    let mut visit = Visit::begin(FakeLibrary::with_albums(FEW_ALBUMS), LONGEST_WAIT)?;
    visit.patience = SHORT_PATIENCE;
    assert!(visit.until(Instant::now(), |_| false).is_err());
    Ok(())
}
