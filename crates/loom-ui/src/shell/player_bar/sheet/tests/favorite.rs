use loom_domain::Favorite;
use loom_subsonic::StarTarget;

use super::super::super::tests::default_tracks;
use super::{click, drawn, expanded, pump, settle};
use crate::fixtures::STARRED_TRACK;
use crate::shell::action_menu::{FAVORITE_LABEL, UNFAVORITE_LABEL};
use crate::shell::test_support::require_fixture;

const FAVORITE: &str = "now-playing-favorite";
const TITLE: &str = "now-playing-title";

fn label(runtime: &rune::Runtime<crate::shell::Shell>) -> Option<String> {
    runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(FAVORITE))
        .and_then(|element| element.label)
}

#[test]
fn the_heart_of_now_playing_marks_the_song_that_plays() {
    let (mut runtime, executor, connector) = expanded();
    let track = require_fixture(default_tracks().into_iter().next());
    assert_eq!(label(&runtime).as_deref(), Some(FAVORITE_LABEL));

    click(&mut runtime, FAVORITE);
    assert_eq!(label(&runtime).as_deref(), Some(UNFAVORITE_LABEL));
    pump(&mut runtime, &executor);

    assert_eq!(
        connector.library.favorite_changes(),
        [(StarTarget::Track(track.id), Favorite::Starred)]
    );
}

#[test]
fn a_favorite_song_starts_with_its_heart_filled() {
    let mut tracks = default_tracks();
    tracks.rotate_left(STARRED_TRACK);
    let (runtime, _, _) = super::expanded_with(tracks, loom_domain::Settings::default());
    assert_eq!(label(&runtime).as_deref(), Some(UNFAVORITE_LABEL));
}

#[test]
fn a_long_title_leaves_room_for_the_heart() {
    let mut tracks = default_tracks();
    if let Some(track) = tracks.first_mut() {
        track.title = "A very long title that does not fit beside the heart ".repeat(4);
    }
    let (mut runtime, _, _) = super::expanded_with(tracks, loom_domain::Settings::default());
    settle(&mut runtime);
    let title = drawn(&runtime, TITLE);
    let heart = drawn(&runtime, FAVORITE);
    let cover = drawn(&runtime, super::SHEET_COVER_KEY);
    assert!(title[0] + title[2] < heart[0], "{title:?} {heart:?}");
    assert!((heart[0] + heart[2] - cover[0] - cover[2]).abs() < 1.0);
}
