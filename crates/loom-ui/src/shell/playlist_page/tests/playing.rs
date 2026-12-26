use loom_domain::{ModeMemory, PlaybackEvent, PlaybackState, PlaylistId, Settings, ShuffleMode};
use rune::Runtime;

use super::super::{PLAY_ID, SHUFFLE_ID, TRACKS_LIST_ID};
use super::{SHORT_PLAYLIST, open_default, open_page};
use crate::MusicLibrary;
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeConnector, FakeLibrary};
use crate::shell::Shell;
use crate::shell::player_bar::EVENT_POLL_INTERVAL;
use crate::shell::test_support::{click, open_library, pump, require_fixture, settle};

const PLAYING_MARK_KEY: &str = "playing-mark";

fn playlist_tracks(connector: &FakeConnector) -> Vec<loom_domain::Track> {
    let playlist = require_fixture(PlaylistId::try_from("playlist-1").ok());
    require_fixture(connector.library.playlist(&playlist).ok()).tracks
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
fn opening_a_playlist_marks_the_playing_track() {
    let (mut runtime, executor, connector) = open_default();
    let tracks = playlist_tracks(&connector);
    let Some(first) = tracks.first().cloned() else {
        unreachable!("the fixture playlist has tracks");
    };
    runtime.update(|shell, _| shell.play_tracks(vec![first.clone()], 0));
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![
            PlaybackEvent::TrackStarted(first.id.clone()),
            PlaybackEvent::StateChanged(PlaybackState::Playing),
        ],
    );
    open_page(&mut runtime, &executor, SHORT_PLAYLIST);
    assert!(
        runtime.find(PLAYING_MARK_KEY).is_some(),
        "the playlist marks the playing track"
    );
}

#[test]
fn playlist_tracks_follow_track_and_state_changes() {
    let (mut runtime, executor, connector) = open_default();
    runtime.window_focus(true);
    open_page(&mut runtime, &executor, SHORT_PLAYLIST);
    click(&mut runtime, &format!("{TRACKS_LIST_ID}-0"));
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
        unreachable!("the playlist row starts playback");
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
        "the playlist marks the playing track"
    );
    assert!(
        runtime.next_wake().is_some(),
        "the mark animates while playing"
    );

    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::StateChanged(PlaybackState::Paused)],
    );
    assert!(
        runtime.find(PLAYING_MARK_KEY).is_some(),
        "the paused track stays marked"
    );
    assert!(runtime.next_wake().is_none(), "the mark rests while paused");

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

#[test]
fn playlist_play_and_shuffle_use_the_player_and_remember_shuffle() {
    let settings = Settings {
        mode_memory: ModeMemory::Remember,
        ..Settings::default()
    };
    let (mut runtime, executor, connector) =
        require_fixture(open_library(FakeLibrary::default(), settings));
    open_page(&mut runtime, &executor, SHORT_PLAYLIST);
    let tracks = playlist_tracks(&connector);
    let last_play = |connector: &FakeConnector| {
        connector
            .player
            .commands()
            .into_iter()
            .rev()
            .find_map(|command| match command {
                loom_audio::Command::Play(queue) => Some(queue),
                _ => None,
            })
    };

    click(&mut runtime, PLAY_ID);
    pump(&mut runtime, &executor);
    let played = require_fixture(last_play(&connector));
    assert_eq!(
        played.current().map(|track| &track.id),
        tracks.first().map(|track| &track.id)
    );
    assert_eq!(played.upcoming().count() + 1, tracks.len());
    assert_eq!(played.shuffle_mode(), ShuffleMode::Off);

    click(&mut runtime, SHUFFLE_ID);
    pump(&mut runtime, &executor);
    let shuffled = require_fixture(last_play(&connector));
    assert_eq!(shuffled.shuffle_mode(), ShuffleMode::On);
    assert_eq!(shuffled.upcoming().count() + 1, tracks.len());
    assert_eq!(runtime.state.settings.shuffle, ShuffleMode::On);
}
