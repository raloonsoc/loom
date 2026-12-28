use std::time::Duration;

use loom_audio::Command;
use loom_domain::{
    HistoryRecording, Listen, ListenEnd, PlaybackEvent, PlaybackState, Settings, StationUrl,
    Submission, Track, TrackId, TrackOrigin,
};
use rune::{CloseResponse, Runtime};

use super::{default_tracks, deliver, other_tracks, runtime_with, start_track, tick};
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeConnector, MemorySettings};
use crate::shell::Shell;

type Playing = (
    Runtime<Shell>,
    std::sync::Arc<ManualExecutor>,
    std::sync::Arc<FakeConnector>,
);

const STEP: Duration = Duration::from_secs(1);
const TRACK_LENGTH: Duration = Duration::from_secs(180);
const STATION: &str = "https://radio.example.com/stream";

fn playing(tracks: Vec<Track>) -> Playing {
    playing_with(tracks, Settings::default())
}

fn playing_with(tracks: Vec<Track>, settings: Settings) -> Playing {
    let connector = std::sync::Arc::new(FakeConnector::default());
    let store = std::sync::Arc::new(MemorySettings::default());
    let (mut runtime, executor) = runtime_with(&connector, &store, settings, None);
    start_track(&mut runtime, &connector, tracks);
    tick(&mut runtime, &executor);
    (runtime, executor, connector)
}

fn hear((runtime, executor, connector): &mut Playing, from: Duration, to: Duration) {
    let mut events = Vec::new();
    let mut position = from;
    while position <= to {
        events.push(PlaybackEvent::Progress { position });
        position += STEP;
    }
    deliver(runtime, executor, connector, events);
}

fn move_to((runtime, executor, connector): &mut Playing, track: &TrackId) {
    deliver(
        runtime,
        executor,
        connector,
        vec![
            PlaybackEvent::QueueChanged {
                current: Some(track.clone()),
                played: Vec::new(),
                upcoming: Vec::new(),
            },
            PlaybackEvent::TrackStarted(track.clone()),
        ],
    );
}

fn command(playing: &mut Playing, command: Command) {
    let (runtime, ..) = playing;
    runtime.update(|shell, _| {
        shell.send_playback(command);
    });
}

fn summary(connector: &FakeConnector) -> Vec<(TrackId, Duration, ListenEnd)> {
    connector
        .history
        .listens()
        .into_iter()
        .map(
            |Listen {
                 track, heard, end, ..
             }| (track, heard, end),
        )
        .collect()
}

fn id(index: usize) -> TrackId {
    default_tracks()[index].id.clone()
}

#[test]
fn a_track_that_ends_on_its_own_is_recorded_as_finished() {
    let mut playing = playing(default_tracks());
    hear(&mut playing, Duration::ZERO, TRACK_LENGTH);

    move_to(&mut playing, &id(1));

    assert_eq!(
        summary(&playing.2),
        [(id(0), TRACK_LENGTH, ListenEnd::Finished)]
    );
    let listen = &playing.2.history.listens()[0];
    assert_eq!(listen.length, Some(TRACK_LENGTH));
}

#[test]
fn the_last_track_of_the_queue_is_recorded_when_the_queue_finishes() {
    let mut playing = playing(default_tracks());
    hear(&mut playing, Duration::ZERO, TRACK_LENGTH);

    let (runtime, executor, connector) = &mut playing;
    deliver(
        runtime,
        executor,
        connector,
        vec![
            PlaybackEvent::QueueFinished,
            PlaybackEvent::StateChanged(PlaybackState::Stopped),
        ],
    );

    assert_eq!(
        summary(&playing.2),
        [(id(0), TRACK_LENGTH, ListenEnd::Finished)]
    );
}

#[test]
fn pressing_next_records_a_skip() {
    let mut playing = playing(default_tracks());
    hear(&mut playing, Duration::ZERO, Duration::from_secs(10));

    command(&mut playing, Command::Next);
    move_to(&mut playing, &id(1));

    assert_eq!(
        summary(&playing.2),
        [(id(0), Duration::from_secs(10), ListenEnd::Skipped)]
    );
}

#[test]
fn playing_something_else_is_not_a_skip() {
    let mut playing = playing(default_tracks());
    hear(&mut playing, Duration::ZERO, Duration::from_secs(10));
    let other = other_tracks();
    let first = other[0].id.clone();

    playing
        .0
        .update(move |shell, _| shell.play_tracks(other, 0));
    command(&mut playing, Command::Next);
    move_to(&mut playing, &first);

    assert_eq!(
        summary(&playing.2),
        [(id(0), Duration::from_secs(10), ListenEnd::Other)]
    );
}

#[test]
fn stopping_records_what_was_heard() {
    let mut playing = playing(default_tracks());
    hear(&mut playing, Duration::ZERO, Duration::from_secs(10));

    command(&mut playing, Command::Stop);
    let (runtime, executor, connector) = &mut playing;
    deliver(
        runtime,
        executor,
        connector,
        vec![PlaybackEvent::StateChanged(PlaybackState::Stopped)],
    );

    assert_eq!(
        summary(&playing.2),
        [(id(0), Duration::from_secs(10), ListenEnd::Other)]
    );
}

#[test]
fn seeking_is_not_counted_as_listening() {
    let mut playing = playing(default_tracks());
    hear(&mut playing, Duration::ZERO, Duration::from_secs(10));
    command(&mut playing, Command::Seek(Duration::from_secs(175)));
    hear(&mut playing, Duration::from_secs(175), TRACK_LENGTH);

    move_to(&mut playing, &id(1));

    assert_eq!(
        summary(&playing.2),
        [(id(0), Duration::from_secs(15), ListenEnd::Finished)]
    );
}

#[test]
fn closing_the_window_records_the_track_being_heard() {
    let mut playing = playing(default_tracks());
    hear(&mut playing, Duration::ZERO, Duration::from_secs(10));

    let (runtime, executor, connector) = &mut playing;
    let mut response = CloseResponse::Close;
    runtime.update(|shell, _| response = shell.close_requested());
    tick(runtime, executor);

    assert_eq!(response, CloseResponse::Defer);
    assert_eq!(
        summary(connector),
        [(id(0), Duration::from_secs(10), ListenEnd::Other)]
    );
}

#[test]
fn a_track_that_was_never_heard_is_not_recorded() {
    let mut playing = playing(default_tracks());

    command(&mut playing, Command::Next);
    move_to(&mut playing, &id(1));

    assert_eq!(summary(&playing.2), []);
}

#[test]
fn radio_and_podcasts_are_not_recorded() {
    let Ok(station) = StationUrl::try_from(STATION) else {
        unreachable!("the fixture station is valid");
    };
    for origin in [TrackOrigin::Radio(station), TrackOrigin::Podcast] {
        let mut tracks = default_tracks();
        tracks[0].origin = origin;
        let mut playing = playing(tracks);
        hear(&mut playing, Duration::ZERO, Duration::from_secs(60));

        move_to(&mut playing, &id(1));

        assert_eq!(summary(&playing.2), []);
    }
}

#[test]
fn a_history_that_cannot_be_saved_leaves_playback_and_scrobbling_alone() {
    let mut playing = playing(default_tracks());
    playing.2.history.break_down();
    hear(&mut playing, Duration::ZERO, TRACK_LENGTH);

    move_to(&mut playing, &id(1));

    let (runtime, ..) = &playing;
    assert_eq!(
        runtime.state.now_playing(),
        Some((id(1), PlaybackState::Playing))
    );
    assert!(
        playing
            .2
            .library
            .scrobbles()
            .iter()
            .any(|(track, submission)| *track == id(0)
                && matches!(submission, Submission::Played { .. }))
    );
}

#[test]
fn nothing_is_recorded_while_recording_is_off() {
    let mut playing = playing_with(
        default_tracks(),
        Settings {
            history_recording: HistoryRecording::Off,
            ..Settings::default()
        },
    );
    hear(&mut playing, Duration::ZERO, TRACK_LENGTH);

    move_to(&mut playing, &id(1));

    assert_eq!(summary(&playing.2), []);
}

#[test]
fn turning_recording_off_forgets_the_song_being_heard() {
    let mut playing = playing(default_tracks());
    hear(&mut playing, Duration::ZERO, Duration::from_secs(60));

    playing
        .0
        .update(|shell, _| shell.set_history_recording(HistoryRecording::Off));
    hear(&mut playing, Duration::from_secs(60), TRACK_LENGTH);
    move_to(&mut playing, &id(1));

    assert_eq!(summary(&playing.2), []);
}

#[test]
fn turning_recording_on_records_from_the_next_song() {
    let mut playing = playing_with(
        default_tracks(),
        Settings {
            history_recording: HistoryRecording::Off,
            ..Settings::default()
        },
    );
    hear(&mut playing, Duration::ZERO, Duration::from_secs(60));

    playing
        .0
        .update(|shell, _| shell.set_history_recording(HistoryRecording::On));
    move_to(&mut playing, &id(1));
    hear(&mut playing, Duration::ZERO, Duration::from_secs(10));
    command(&mut playing, Command::Next);
    move_to(&mut playing, &id(2));

    assert_eq!(
        summary(&playing.2),
        [(id(1), Duration::from_secs(10), ListenEnd::Skipped)]
    );
}
