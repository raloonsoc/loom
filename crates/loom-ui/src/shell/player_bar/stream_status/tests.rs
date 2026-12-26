use std::sync::Arc;

use loom_audio::Command;
use loom_domain::{PlaybackEvent, PlaybackState, Settings, StreamHealth, StreamInterruption};

use super::super::sheet::SHEET_SLIDE;
use super::super::tests::{
    advance, default_tracks, deliver, last_command, player, runtime_with, started, text_present,
};
use super::super::view::{BAR_KEY, EXPAND_KEY, TOGGLE_KEY};
use super::{
    RECOVERY_BANNER_DURATION, SHEET_STREAM_STATUS_KEY, STREAM_STATUS_KEY, StatusTone,
    status_presentation,
};
use crate::fixtures::{FakeConnector, MemorySettings};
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
