use std::sync::Arc;

use loom_audio::Command;
use loom_domain::{PlaybackEvent, PlaybackState, Settings, StreamHealth, StreamInterruption};

use super::super::sheet::SHEET_SLIDE;
use super::super::tests::{
    advance, covered_tracks, default_tracks, deliver, last_command, other_tracks, player,
    runtime_with, started, text_present,
};
use super::super::view::{BAR_KEY, EXPAND_KEY, NEXT_KEY, TOGGLE_KEY};
use super::{
    RECOVERY_BANNER_DURATION, RETRY_ICON_KEY, SHEET_STREAM_STATUS_KEY, STREAM_STATUS_KEY,
    StatusTone, status_presentation,
};
use crate::fixtures::{FakeConnector, FakeLibrary, MemorySettings};
use crate::shell::test_support::click;

#[test]
fn maps_every_stream_health_state_to_its_presentation() {
    assert_eq!(status_presentation(StreamHealth::Healthy, false), None);

    let recovered = status_presentation(StreamHealth::Healthy, true);
    assert_eq!(
        recovered.as_ref().map(|item| item.tone),
        Some(StatusTone::Recovered)
    );
    assert_eq!(
        recovered.as_ref().map(|item| item.label.as_ref()),
        Some("Stream resumed")
    );
    assert_eq!(recovered.as_ref().map(|item| item.retryable), Some(false));

    let buffering = status_presentation(StreamHealth::Buffering, false);
    assert_eq!(
        buffering.as_ref().map(|item| item.tone),
        Some(StatusTone::Buffering)
    );
    assert_eq!(
        buffering.as_ref().map(|item| item.label.as_ref()),
        Some("Buffering…")
    );
    assert_eq!(buffering.as_ref().map(|item| item.busy), Some(true));
    assert_eq!(buffering.as_ref().map(|item| item.retryable), Some(false));

    let stalled = status_presentation(StreamHealth::Stalled, false);
    assert_eq!(
        stalled.as_ref().map(|item| item.tone),
        Some(StatusTone::Warning)
    );
    assert_eq!(
        stalled.as_ref().map(|item| item.label.as_ref()),
        Some("Stream stalled · Retry")
    );
    assert_eq!(stalled.as_ref().map(|item| item.busy), Some(true));
    assert_eq!(stalled.as_ref().map(|item| item.retryable), Some(true));

    let reconnecting = status_presentation(
        StreamHealth::Reconnecting {
            attempt: 2,
            max_attempts: 3,
        },
        false,
    );
    assert_eq!(
        reconnecting.as_ref().map(|item| item.tone),
        Some(StatusTone::Warning)
    );
    assert_eq!(
        reconnecting.as_ref().map(|item| item.label.as_ref()),
        Some("Reconnecting (2/3)…")
    );
    assert_eq!(reconnecting.as_ref().map(|item| item.busy), Some(true));
    assert_eq!(reconnecting.as_ref().map(|item| item.retryable), Some(true));

    let interrupted = status_presentation(
        StreamHealth::Interrupted(StreamInterruption::ConnectionLost),
        false,
    );
    assert_eq!(
        interrupted.as_ref().map(|item| item.tone),
        Some(StatusTone::Error)
    );
    assert_eq!(
        interrupted.as_ref().map(|item| item.label.as_ref()),
        Some("Connection lost · Retry")
    );
    assert_eq!(interrupted.as_ref().map(|item| item.retryable), Some(true));

    let timed_out = status_presentation(
        StreamHealth::Interrupted(StreamInterruption::TimedOut),
        false,
    );
    assert_eq!(
        timed_out.as_ref().map(|item| item.label.as_ref()),
        Some("Stream timed out · Retry")
    );

    let unreachable = status_presentation(
        StreamHealth::Interrupted(StreamInterruption::ServerUnreachable),
        false,
    );
    assert_eq!(
        unreachable.as_ref().map(|item| item.label.as_ref()),
        Some("Server unreachable · Retry")
    );
}

#[test]
fn normal_playback_and_manual_pause_show_no_stream_status_indicator() {
    let (mut runtime, executor, connector) = started();

    assert!(runtime.presented(STREAM_STATUS_KEY).is_none());

    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::StateChanged(PlaybackState::Paused)],
    );

    assert!(runtime.presented(STREAM_STATUS_KEY).is_none());
}

#[test]
fn shows_stream_disruptions_retries_on_click_and_clears_after_recovery() {
    let (mut runtime, executor, connector) = started();

    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::StreamHealthChanged(StreamHealth::Buffering)],
    );
    assert!(runtime.presented(STREAM_STATUS_KEY).is_some());
    assert!(text_present(&runtime, "Buffering…"));

    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::StreamHealthChanged(StreamHealth::Stalled)],
    );
    assert!(runtime.presented(STREAM_STATUS_KEY).is_some());
    assert!(text_present(&runtime, "Stream stalled · Retry"));

    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![
            PlaybackEvent::StateChanged(PlaybackState::Paused),
            PlaybackEvent::StreamHealthChanged(StreamHealth::Interrupted(
                StreamInterruption::ConnectionLost,
            )),
        ],
    );
    assert!(runtime.presented(STREAM_STATUS_KEY).is_some());
    assert!(text_present(&runtime, "Connection lost · Retry"));

    click(&mut runtime, STREAM_STATUS_KEY);
    assert_eq!(last_command(&connector), Some(Command::Retry));

    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![
            PlaybackEvent::StreamHealthChanged(StreamHealth::Healthy),
            PlaybackEvent::StateChanged(PlaybackState::Playing),
        ],
    );
    assert!(
        runtime.presented(STREAM_STATUS_KEY).is_some(),
        "briefly shows the recovery confirmation"
    );
    assert_eq!(
        player(&runtime).and_then(|player| player
            .stream_status
            .presentation()
            .map(|presentation| presentation.tone)),
        Some(StatusTone::Recovered)
    );
    assert!(text_present(&runtime, "Stream resumed"));

    advance(&mut runtime, &executor, RECOVERY_BANNER_DURATION);
    assert!(runtime.presented(STREAM_STATUS_KEY).is_none());
}

#[test]
fn toggle_playback_retries_when_stream_is_interrupted() {
    let (mut runtime, executor, connector) = started();

    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![
            PlaybackEvent::StateChanged(PlaybackState::Paused),
            PlaybackEvent::StreamHealthChanged(StreamHealth::Interrupted(
                StreamInterruption::TimedOut,
            )),
        ],
    );

    click(&mut runtime, TOGGLE_KEY);
    assert_eq!(last_command(&connector), Some(Command::Retry));
}

#[test]
fn shows_the_stream_status_in_the_now_playing_sheet() {
    let (mut runtime, executor, connector) = started();
    click(&mut runtime, EXPAND_KEY);
    advance(&mut runtime, &executor, SHEET_SLIDE);

    assert!(runtime.presented(SHEET_STREAM_STATUS_KEY).is_none());

    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::StreamHealthChanged(
            StreamHealth::Interrupted(StreamInterruption::ServerUnreachable),
        )],
    );

    assert!(runtime.presented(SHEET_STREAM_STATUS_KEY).is_some());
    assert!(text_present(&runtime, "Server unreachable · Retry"));
    click(&mut runtime, SHEET_STREAM_STATUS_KEY);
    assert_eq!(last_command(&connector), Some(Command::Retry));
}

#[test]
fn starting_a_track_while_offline_reveals_the_player_bar_with_the_error() {
    let connector = Arc::new(FakeConnector::default());
    let store = Arc::new(MemorySettings::default());
    let (mut runtime, executor) = runtime_with(&connector, &store, Settings::default(), None);
    let tracks = default_tracks();
    runtime.update(move |shell, _| shell.play_tracks(tracks, 0));

    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![
            PlaybackEvent::StateChanged(PlaybackState::Paused),
            PlaybackEvent::StreamHealthChanged(StreamHealth::Interrupted(
                StreamInterruption::ConnectionLost,
            )),
        ],
    );

    assert!(runtime.presented(BAR_KEY).is_some());
    assert!(runtime.presented(STREAM_STATUS_KEY).is_some());
    assert!(text_present(&runtime, "Connection lost · Retry"));
}

#[test]
fn requested_track_takes_priority_over_previous_track_when_offline() {
    let (mut runtime, executor, connector) = started();
    let other = other_tracks();
    let Some(expected_title) = other.first().map(|track| track.title.clone()) else {
        unreachable!("other album has a track");
    };
    runtime.update(move |shell, _| shell.play_tracks(other, 0));

    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![
            PlaybackEvent::StateChanged(PlaybackState::Paused),
            PlaybackEvent::StreamHealthChanged(StreamHealth::Interrupted(
                StreamInterruption::ConnectionLost,
            )),
        ],
    );

    assert!(runtime.presented(BAR_KEY).is_some());
    assert!(runtime.presented(STREAM_STATUS_KEY).is_some());
    assert!(text_present(&runtime, &expected_title));
}

#[test]
fn next_jump_and_auto_advance_show_the_requested_track_while_disrupted() {
    let (mut runtime, executor, connector) = started();
    let tracks = default_tracks();
    let [first, second, third, ..] = tracks.as_slice() else {
        unreachable!("default album has at least three tracks");
    };
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::QueueChanged {
            played: Vec::new(),
            upcoming: vec![second.id.clone(), third.id.clone()],
        }],
    );

    click(&mut runtime, NEXT_KEY);
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::StreamHealthChanged(StreamHealth::Buffering)],
    );
    assert!(text_present(&runtime, &second.title));

    let jump_id = third.id.clone();
    runtime.update(move |shell, _| shell.jump_to(jump_id));
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::StreamHealthChanged(StreamHealth::Buffering)],
    );
    assert!(text_present(&runtime, &third.title));

    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![
            PlaybackEvent::StreamHealthChanged(StreamHealth::Healthy),
            PlaybackEvent::TrackStarted(first.id.clone()),
            PlaybackEvent::QueueChanged {
                played: Vec::new(),
                upcoming: vec![second.id.clone(), third.id.clone()],
            },
            PlaybackEvent::QueueChanged {
                played: vec![first.id.clone()],
                upcoming: vec![third.id.clone()],
            },
            PlaybackEvent::StreamHealthChanged(StreamHealth::Buffering),
        ],
    );
    assert!(text_present(&runtime, &second.title));
}

#[test]
fn manual_retry_sequence_shows_stream_resumed_once_playing() {
    let (mut runtime, executor, connector) = started();
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![
            PlaybackEvent::StateChanged(PlaybackState::Paused),
            PlaybackEvent::StreamHealthChanged(StreamHealth::Interrupted(
                StreamInterruption::ConnectionLost,
            )),
        ],
    );

    click(&mut runtime, STREAM_STATUS_KEY);
    assert_eq!(last_command(&connector), Some(Command::Retry));

    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![
            PlaybackEvent::StateChanged(PlaybackState::Loading),
            PlaybackEvent::StreamHealthChanged(StreamHealth::Buffering),
            PlaybackEvent::StreamHealthChanged(StreamHealth::Healthy),
        ],
    );
    assert!(!text_present(&runtime, "Stream resumed"));

    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::StateChanged(PlaybackState::Playing)],
    );
    assert!(text_present(&runtime, "Stream resumed"));
}

#[test]
fn pause_during_reconnect_does_not_show_stream_resumed() {
    let (mut runtime, executor, connector) = started();
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::StreamHealthChanged(
            StreamHealth::Reconnecting {
                attempt: 1,
                max_attempts: 3,
            },
        )],
    );
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![
            PlaybackEvent::StateChanged(PlaybackState::Paused),
            PlaybackEvent::StreamHealthChanged(StreamHealth::Healthy),
        ],
    );

    assert!(!text_present(&runtime, "Stream resumed"));
    assert!(runtime.presented(STREAM_STATUS_KEY).is_none());
}

#[test]
fn next_while_interrupted_does_not_show_stream_resumed() {
    let (mut runtime, executor, connector) = started();
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![
            PlaybackEvent::StateChanged(PlaybackState::Paused),
            PlaybackEvent::StreamHealthChanged(StreamHealth::Interrupted(
                StreamInterruption::ConnectionLost,
            )),
        ],
    );

    click(&mut runtime, NEXT_KEY);
    assert_eq!(last_command(&connector), Some(Command::Next));
    assert!(
        runtime.presented(STREAM_STATUS_KEY).is_none(),
        "next clears the pill immediately"
    );
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![
            PlaybackEvent::StreamHealthChanged(StreamHealth::Healthy),
            PlaybackEvent::StateChanged(PlaybackState::Playing),
        ],
    );

    assert!(!text_present(&runtime, "Stream resumed"));
    assert!(runtime.presented(STREAM_STATUS_KEY).is_none());
}

#[test]
fn starting_a_new_play_clears_stream_status() {
    let (mut runtime, executor, connector) = started();
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::StreamHealthChanged(
            StreamHealth::Interrupted(StreamInterruption::ConnectionLost),
        )],
    );
    assert!(runtime.presented(STREAM_STATUS_KEY).is_some());

    let tracks = other_tracks();
    runtime.update(move |shell, _| shell.play_tracks(tracks, 0));
    runtime.frame(0.0);

    assert!(runtime.presented(STREAM_STATUS_KEY).is_none());
}

#[test]
fn new_drop_clears_stream_resumed_banner() {
    let (mut runtime, executor, connector) = started();
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::StreamHealthChanged(StreamHealth::Stalled)],
    );
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::StreamHealthChanged(StreamHealth::Healthy)],
    );
    assert!(text_present(&runtime, "Stream resumed"));

    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::StreamHealthChanged(StreamHealth::Buffering)],
    );
    assert!(!text_present(&runtime, "Stream resumed"));
    assert!(text_present(&runtime, "Buffering…"));

    advance(&mut runtime, &executor, RECOVERY_BANNER_DURATION);
    assert!(text_present(&runtime, "Buffering…"));
}

#[test]
fn retry_icon_is_shown_only_when_interrupted() {
    let (mut runtime, executor, connector) = started();
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::StreamHealthChanged(StreamHealth::Buffering)],
    );
    assert!(runtime.presented(RETRY_ICON_KEY).is_none());

    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::StreamHealthChanged(
            StreamHealth::Interrupted(StreamInterruption::ConnectionLost),
        )],
    );
    assert!(runtime.presented(RETRY_ICON_KEY).is_some());

    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![
            PlaybackEvent::StreamHealthChanged(StreamHealth::Healthy),
            PlaybackEvent::StateChanged(PlaybackState::Playing),
        ],
    );
    assert!(runtime.presented(RETRY_ICON_KEY).is_none());
}

#[test]
fn slow_first_load_requests_cover_art_and_updates_sheet_remaining() {
    let connector = Arc::new(FakeConnector::with_library(FakeLibrary::with_track_covers()));
    let store = Arc::new(MemorySettings::default());
    let (mut runtime, executor) = runtime_with(&connector, &store, Settings::default(), None);
    let tracks = covered_tracks();
    let Some(cover) = tracks.first().and_then(|track| track.cover_art.clone()) else {
        unreachable!("covered track has cover art");
    };
    runtime.update(move |shell, _| shell.play_tracks(tracks, 0));

    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::StreamHealthChanged(StreamHealth::Buffering)],
    );
    let loaded = runtime
        .state
        .browser()
        .is_some_and(|browser| browser.covers.image(&cover).is_some());
    assert!(loaded, "slow first load requests the requested track cover");

    click(&mut runtime, EXPAND_KEY);
    advance(&mut runtime, &executor, SHEET_SLIDE);
    assert!(!text_present(&runtime, "-–:––"));
}
