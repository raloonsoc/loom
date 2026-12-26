use loom_domain::{ArtistId, PlaybackEvent, PlaybackState, Track};
use loom_subsonic::SongCount;
use rune::Runtime;

use super::super::{ALBUM_TILE_PREFIX, TOP_SONG_COUNT, TOP_SONGS_LIST_ID};
use super::{artist_settings, open_artist, require_fixture};
use crate::MusicLibrary;
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeConnector, FakeLibrary};
use crate::shell::Shell;
use crate::shell::player_bar::EVENT_POLL_INTERVAL;
use crate::shell::test_support::{click, open_library, pump, settle};

const TALL_VIEWPORT: (f32, f32) = (1280.0, 1600.0);
const PLAYING_MARK_KEY: &str = "playing-mark";
const NOW_PLAYING_TOGGLE_KEY: &str = "album-card-toggle";

fn top_songs() -> Vec<Track> {
    let library = FakeLibrary::default();
    let count = require_fixture(SongCount::new(TOP_SONG_COUNT).ok());
    require_fixture(library.top_songs("Artist 0", count).ok())
}

fn deliver(
    runtime: &mut Runtime<Shell>,
    executor: &ManualExecutor,
    connector: &FakeConnector,
    events: Vec<PlaybackEvent>,
) {
    for event in events {
        connector.emit(event);
    }
    executor.advance(EVENT_POLL_INTERVAL);
    pump(runtime, executor);
    settle(runtime);
}

#[test]
fn opening_an_artist_marks_the_playing_top_song_without_marking_album_cards() {
    let tracks = top_songs();
    let Some(first) = tracks.first().cloned() else {
        unreachable!("the fixture artist has top songs");
    };
    let Some((mut runtime, executor, connector)) =
        open_library(FakeLibrary::default(), artist_settings())
    else {
        unreachable!("the test setup is available");
    };
    runtime.window_focus(true);
    runtime.update(|shell, _| shell.play_tracks(tracks, 0));
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![
            PlaybackEvent::TrackStarted(first.id.clone()),
            PlaybackEvent::StateChanged(PlaybackState::Playing),
        ],
    );
    let artist = require_fixture(ArtistId::try_from("artist-0").ok());
    runtime.update(|shell, _| shell.open_artist(artist));
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    runtime.set_viewport(TALL_VIEWPORT, 1.0);
    settle(&mut runtime);
    assert!(
        runtime.find(PLAYING_MARK_KEY).is_some(),
        "the top song is marked"
    );
    assert!(runtime.next_wake().is_some(), "the top song mark animates");
    assert!(
        runtime.find(&format!("{ALBUM_TILE_PREFIX}-0")).is_some(),
        "the artist shows its album card"
    );
    assert!(
        runtime.find(NOW_PLAYING_TOGGLE_KEY).is_none(),
        "artist album cards have no cover toggle"
    );
    let marks_in_tiles = runtime
        .elements()
        .into_iter()
        .filter(|element| element.key.as_deref() == Some(PLAYING_MARK_KEY))
        .any(|element| element.path.contains(ALBUM_TILE_PREFIX));
    assert!(
        !marks_in_tiles,
        "artist album cards do not show the playing mark"
    );
}

#[test]
fn top_songs_follow_track_and_state_changes_while_open() {
    let Some((mut runtime, executor, connector)) = open_artist(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    runtime.window_focus(true);
    runtime.set_viewport(TALL_VIEWPORT, 1.0);
    settle(&mut runtime);
    click(&mut runtime, &format!("{TOP_SONGS_LIST_ID}-0"));
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let started = connector
        .player
        .commands()
        .into_iter()
        .rev()
        .find_map(|command| match command {
            loom_audio::Command::Play(queue) => queue.current().map(|track| track.id.clone()),
            _ => None,
        });
    let Some(started) = started else {
        unreachable!("the top song starts playback");
    };
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![
            PlaybackEvent::TrackStarted(started),
            PlaybackEvent::StateChanged(PlaybackState::Playing),
        ],
    );
    assert!(
        runtime.find(PLAYING_MARK_KEY).is_some(),
        "the top song is marked"
    );
    assert!(runtime.next_wake().is_some(), "the top song mark animates");

    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::StateChanged(PlaybackState::Paused)],
    );
    assert!(
        runtime.find(PLAYING_MARK_KEY).is_some(),
        "the paused top song stays marked"
    );
    assert!(
        runtime.next_wake().is_none(),
        "the top song mark rests while paused"
    );

    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::QueueFinished],
    );
    assert!(
        runtime.find(PLAYING_MARK_KEY).is_none(),
        "the mark clears at the end of the queue"
    );
}
