use std::sync::Arc;
use std::time::{Duration, SystemTime};

use loom_domain::{PlaybackEvent, PlaybackState, Settings, Submission, TrackId};
use rune::Runtime;

use super::SCROBBLE_RETRY_INTERVAL;
use crate::ScrobbleBacklog;
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeConnector, MemorySettings};
use crate::shell::Shell;
use crate::shell::player_bar::tests::{deliver, play_first, runtime_with, tick};
use crate::shell::test_support::pump;

const TRACKS: [&str; 3] = ["album-0-track-0", "album-0-track-1", "album-0-track-2"];
const STEP: Duration = Duration::from_secs(1);
const PAST_THE_THRESHOLD: Duration = Duration::from_secs(100);

fn listen_past_the_threshold(
    runtime: &mut Runtime<Shell>,
    executor: &ManualExecutor,
    connector: &FakeConnector,
) {
    let mut events = Vec::new();
    let mut position = Duration::ZERO;
    while position <= PAST_THE_THRESHOLD {
        events.push(PlaybackEvent::Progress { position });
        position += STEP;
    }
    deliver(runtime, executor, connector, events);
}

fn played(connector: &FakeConnector) -> Vec<(String, Submission)> {
    connector
        .library
        .scrobbles()
        .into_iter()
        .filter(|(_, submission)| matches!(submission, Submission::Played { .. }))
        .map(|(track, submission)| (track.to_string(), submission))
        .collect()
}

fn kept(connector: &FakeConnector) -> Vec<(String, Submission)> {
    connector
        .backlog
        .plays()
        .into_iter()
        .map(|play| {
            (
                play.track.to_string(),
                Submission::Played {
                    started_at: play.started_at,
                },
            )
        })
        .collect()
}

fn track_id(track: &str) -> TrackId {
    let Ok(track) = TrackId::try_from(track) else {
        unreachable!("the fixture track id is valid");
    };
    track
}

fn started(connector: &Arc<FakeConnector>) -> (Runtime<Shell>, Arc<ManualExecutor>) {
    let store = Arc::new(MemorySettings::default());
    let (mut runtime, executor) = runtime_with(connector, &store, Settings::default(), None);
    play_first(&mut runtime, connector, PlaybackState::Playing);
    tick(&mut runtime, &executor);
    runtime.frame(0.0);
    (runtime, executor)
}

#[test]
fn plays_heard_offline_are_sent_in_order_once_the_server_is_back() {
    let connector = Arc::new(FakeConnector::default());
    connector.library.set_offline(true);
    let (mut runtime, executor) = started(&connector);
    listen_past_the_threshold(&mut runtime, &executor, &connector);
    for track in &TRACKS[1..] {
        deliver(
            &mut runtime,
            &executor,
            &connector,
            vec![
                PlaybackEvent::StateChanged(PlaybackState::Loading),
                PlaybackEvent::TrackStarted(track_id(track)),
                PlaybackEvent::StateChanged(PlaybackState::Playing),
            ],
        );
        listen_past_the_threshold(&mut runtime, &executor, &connector);
    }
    let waiting = kept(&connector);

    connector.library.set_offline(false);
    executor.advance(SCROBBLE_RETRY_INTERVAL);
    pump(&mut runtime, &executor);
    runtime.frame(0.0);
    executor.advance(SCROBBLE_RETRY_INTERVAL);
    pump(&mut runtime, &executor);
    runtime.frame(0.0);

    let order: Vec<&str> = waiting.iter().map(|(track, _)| track.as_str()).collect();
    assert_eq!(order, TRACKS);
    assert_eq!(played(&connector), waiting);
    assert_eq!(connector.backlog.plays(), Vec::new());
}

#[test]
fn plays_kept_before_a_restart_are_sent_when_the_library_opens() {
    let connector = Arc::new(FakeConnector::default());
    for track in TRACKS {
        let kept = connector
            .backlog
            .keep(&track_id(track), SystemTime::UNIX_EPOCH);
        assert!(kept.is_ok());
    }
    let waiting = kept(&connector);
    let store = Arc::new(MemorySettings::default());
    let (mut runtime, executor) = runtime_with(&connector, &store, Settings::default(), None);
    pump(&mut runtime, &executor);
    runtime.frame(0.0);

    assert_eq!(played(&connector), waiting);
    assert_eq!(connector.backlog.plays(), Vec::new());
}

#[test]
fn plays_sent_online_leave_nothing_waiting() {
    let connector = Arc::new(FakeConnector::default());
    let (mut runtime, executor) = started(&connector);

    listen_past_the_threshold(&mut runtime, &executor, &connector);

    assert_eq!(played(&connector).len(), 1);
    assert_eq!(connector.backlog.plays(), Vec::new());
}
