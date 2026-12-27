use loom_domain::{
    ArtistCredits, ArtistId, CreditedArtist, PlaybackEvent, PlaybackState, Settings,
};
use rune::{Cursor, Runtime};

use super::super::Sheet;
use super::super::bookmarks::RESUME_ID;
use super::super::view::{
    BAR_COVER_KEY, BAR_KEY, BAR_TITLE_KEY, NEXT_KEY, PREVIOUS_KEY, PROGRESS_KEY, REPEAT_KEY,
    SHUFFLE_KEY, TOGGLE_KEY, VOLUME_ICON_KEY, VOLUME_KEY,
};
use super::bookmarks::bookmarked_mix;
use super::{default_tracks, player, runtime_with, started, tick};
use crate::fixtures::{FakeConnector, MemorySettings};
use crate::shell::Shell;
use crate::shell::library::Browser;

const EDGE_INSET: f32 = 2.0;
const HALF: f32 = 0.5;
const ARTIST_LINK: &str = "player-artist-link-0";

fn sheet(runtime: &Runtime<Shell>) -> Option<Sheet> {
    runtime.state.browser().map(Browser::sheet)
}

fn rect(runtime: &Runtime<Shell>, key: &str) -> [f32; 4] {
    let Some((rect, _)) = runtime.presented(key) else {
        unreachable!("{key} is drawn");
    };
    rect
}

fn middle(runtime: &Runtime<Shell>, key: &str) -> (f32, f32) {
    let [x, y, width, height] = rect(runtime, key);
    (x + width * HALF, y + height * HALF)
}

fn empty_space(runtime: &Runtime<Shell>) -> (f32, f32) {
    let [x, y, _, height] = rect(runtime, BAR_KEY);
    (x + EDGE_INSET, y + height * HALF)
}

fn press_at(runtime: &mut Runtime<Shell>, point: (f32, f32)) {
    runtime.pointer_down(point.0, point.1);
    runtime.pointer_up(point.0, point.1);
    runtime.frame(0.0);
}

#[test]
fn pressing_the_cover_title_or_empty_space_opens_now_playing() {
    for target in [Some(BAR_COVER_KEY), Some(BAR_TITLE_KEY), None] {
        let (mut runtime, _, _) = started();
        let point = target.map_or_else(|| empty_space(&runtime), |key| middle(&runtime, key));
        press_at(&mut runtime, point);
        assert_eq!(sheet(&runtime), Some(Sheet::Open), "{target:?}");
    }
}

#[test]
fn the_cover_and_title_show_the_pointer_cursor() {
    let (mut runtime, _, _) = started();
    for key in [BAR_COVER_KEY, BAR_TITLE_KEY] {
        let (x, y) = middle(&runtime, key);
        runtime.pointer_move(x, y);
        runtime.frame(0.0);
        assert_eq!(runtime.cursor(), Cursor::Pointer, "{key}");
    }
}

#[test]
fn pressing_a_control_keeps_now_playing_closed() {
    for key in [
        SHUFFLE_KEY,
        PREVIOUS_KEY,
        TOGGLE_KEY,
        NEXT_KEY,
        REPEAT_KEY,
        PROGRESS_KEY,
        VOLUME_ICON_KEY,
        VOLUME_KEY,
    ] {
        let (mut runtime, _, _) = started();
        let point = middle(&runtime, key);
        press_at(&mut runtime, point);
        assert_eq!(sheet(&runtime), Some(Sheet::Closed), "{key}");
    }
}

#[test]
fn pressing_the_disabled_progress_of_an_unknown_length_keeps_now_playing_closed() {
    let connector = std::sync::Arc::new(FakeConnector::default());
    let store = std::sync::Arc::new(MemorySettings::default());
    let (mut runtime, executor) = runtime_with(&connector, &store, Settings::default(), None);
    let mut tracks = default_tracks();
    for track in &mut tracks {
        track.duration = None;
    }
    super::start_track(&mut runtime, &connector, tracks);
    tick(&mut runtime, &executor);
    runtime.frame(0.0);

    let point = middle(&runtime, PROGRESS_KEY);
    press_at(&mut runtime, point);

    assert_eq!(sheet(&runtime), Some(Sheet::Closed));
}

#[test]
fn pressing_the_resume_offer_keeps_now_playing_closed() {
    let (mut runtime, _, _) = bookmarked_mix();
    let point = middle(&runtime, RESUME_ID);
    press_at(&mut runtime, point);
    assert!(player(&runtime).is_some_and(|player| player.bookmarks.offer.is_none()));
    assert_eq!(sheet(&runtime), Some(Sheet::Closed));
}

#[test]
fn pressing_the_artist_link_keeps_now_playing_closed() -> Result<(), Box<dyn std::error::Error>> {
    let connector = std::sync::Arc::new(FakeConnector::default());
    let store = std::sync::Arc::new(MemorySettings::default());
    let (mut runtime, executor) = runtime_with(&connector, &store, Settings::default(), None);
    let mut tracks = default_tracks();
    for track in &mut tracks {
        track.artists = ArtistCredits::new(
            Some("Artist 0".to_owned()),
            vec![CreditedArtist {
                id: Some(ArtistId::try_from("artist-0")?),
                name: "Artist 0".to_owned(),
            }],
        );
    }
    let Some(track) = tracks.first().map(|track| track.id.clone()) else {
        unreachable!("the fixture album has a track");
    };
    runtime.update(move |shell, _| shell.play_tracks(tracks, 0));
    connector.emit(PlaybackEvent::TrackStarted(track));
    connector.emit(PlaybackEvent::StateChanged(PlaybackState::Playing));
    tick(&mut runtime, &executor);
    runtime.frame(0.0);

    assert!(runtime.try_click(ARTIST_LINK).is_ok());
    runtime.frame(0.0);

    assert_eq!(sheet(&runtime), Some(Sheet::Closed));
    Ok(())
}

#[test]
fn a_slider_drag_that_ends_over_empty_space_keeps_now_playing_closed() {
    for key in [PROGRESS_KEY, VOLUME_KEY] {
        let (mut runtime, _, _) = started();
        let from = middle(&runtime, key);
        let to = empty_space(&runtime);
        runtime.pointer_down(from.0, from.1);
        runtime.frame(0.0);
        runtime.pointer_move(to.0, to.1);
        runtime.frame(0.0);
        runtime.pointer_up(to.0, to.1);
        runtime.frame(0.0);
        assert_eq!(sheet(&runtime), Some(Sheet::Closed), "{key}");
    }
}
