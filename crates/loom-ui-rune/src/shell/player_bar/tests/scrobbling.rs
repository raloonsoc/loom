use std::sync::Arc;
use std::time::Duration;

use loom_domain::{PlaybackEvent, PlaybackState, Settings, Submission, TrackId};
use rune::Runtime;

use super::{FIRST_TRACK, deliver, play_first, runtime_with, tick};
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeConnector, MemorySettings};
use crate::shell::Shell;

const SECOND_TRACK: &str = "album-0-track-1";
const STEP: Duration = Duration::from_secs(1);
const PAST_THE_THRESHOLD: Duration = Duration::from_secs(100);
const SKIPPED_AT: Duration = Duration::from_secs(20);
const SEEK_TARGET: Duration = Duration::from_secs(150);

type Started = (Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>);

fn progress(from: Duration, to: Duration) -> Vec<PlaybackEvent> {
    let mut events = Vec::new();
    let mut position = from;
    while position <= to {
        events.push(PlaybackEvent::Progress { position });
        position += STEP;
    }
    events
}

fn kinds(connector: &FakeConnector) -> Vec<(String, &'static str)> {
    connector
        .library
        .scrobbles()
        .into_iter()
        .map(|(track, submission)| {
            let kind = match submission {
                Submission::NowPlaying => "now playing",
                Submission::Played { .. } => "played",
            };
            (track.to_string(), kind)
        })
        .collect()
}

fn start_first_track() -> Started {
    let connector = Arc::new(FakeConnector::default());
    let store = Arc::new(MemorySettings::default());
    let (mut runtime, executor) = runtime_with(&connector, &store, Settings::default(), None);
    play_first(&mut runtime, &connector, PlaybackState::Playing);
    tick(&mut runtime, &executor);
    runtime.frame(0.0);
    (runtime, executor, connector)
}

#[test]
fn listening_past_the_threshold_reports_now_playing_then_one_play() {
    let (mut runtime, executor, connector) = start_first_track();

    deliver(
        &mut runtime,
        &executor,
        &connector,
        progress(Duration::ZERO, PAST_THE_THRESHOLD),
    );

    assert_eq!(
        kinds(&connector),
        vec![
            (FIRST_TRACK.to_owned(), "now playing"),
            (FIRST_TRACK.to_owned(), "played"),
        ]
    );
}

#[test]
fn skipping_early_records_no_play() {
    let (mut runtime, executor, connector) = start_first_track();
    let Ok(second) = TrackId::try_from(SECOND_TRACK) else {
        unreachable!("the fixture track id is valid");
    };

    deliver(
        &mut runtime,
        &executor,
        &connector,
        progress(Duration::ZERO, SKIPPED_AT),
    );
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![
            PlaybackEvent::StateChanged(PlaybackState::Loading),
            PlaybackEvent::TrackStarted(second),
            PlaybackEvent::StateChanged(PlaybackState::Playing),
        ],
    );

    assert_eq!(
        kinds(&connector),
        vec![
            (FIRST_TRACK.to_owned(), "now playing"),
            (SECOND_TRACK.to_owned(), "now playing"),
        ]
    );
}

#[test]
fn seeking_past_the_middle_records_no_play() {
    let (mut runtime, executor, connector) = start_first_track();

    deliver(
        &mut runtime,
        &executor,
        &connector,
        progress(Duration::ZERO, SKIPPED_AT),
    );
    deliver(
        &mut runtime,
        &executor,
        &connector,
        progress(SEEK_TARGET, SEEK_TARGET + SKIPPED_AT),
    );

    assert_eq!(
        kinds(&connector),
        vec![(FIRST_TRACK.to_owned(), "now playing")]
    );
}

#[test]
fn a_track_loaded_paused_is_not_announced_until_it_plays() {
    let (mut runtime, executor, connector) = start_first_track();
    let Ok(second) = TrackId::try_from(SECOND_TRACK) else {
        unreachable!("the fixture track id is valid");
    };

    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![
            PlaybackEvent::StateChanged(PlaybackState::Paused),
            PlaybackEvent::TrackStarted(second),
        ],
    );
    let before_playing = kinds(&connector).len();
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::StateChanged(PlaybackState::Playing)],
    );

    assert_eq!(before_playing, 1);
    assert_eq!(
        kinds(&connector).last(),
        Some(&(SECOND_TRACK.to_owned(), "now playing"))
    );
}
