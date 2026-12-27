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
            current: Some(first.id.clone()),
            played: Vec::new(),
            upcoming: vec![second.id.clone(), third.id.clone()],
        }],
    );

    click(&mut runtime, NEXT_KEY);
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![
            PlaybackEvent::QueueChanged {
                current: Some(second.id.clone()),
                played: vec![first.id.clone()],
                upcoming: vec![third.id.clone()],
            },
            PlaybackEvent::StreamHealthChanged(StreamHealth::Buffering),
        ],
    );
    assert!(text_present(&runtime, &second.title));

    let jump_id = third.id.clone();
    runtime.update(move |shell, _| shell.jump_to(jump_id));
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![
            PlaybackEvent::QueueChanged {
                current: Some(third.id.clone()),
                played: vec![first.id.clone(), second.id.clone()],
                upcoming: Vec::new(),
            },
            PlaybackEvent::StreamHealthChanged(StreamHealth::Buffering),
        ],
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
                current: Some(first.id.clone()),
                played: Vec::new(),
                upcoming: vec![second.id.clone(), third.id.clone()],
            },
            PlaybackEvent::QueueChanged {
                current: Some(second.id.clone()),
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

    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::StreamHealthChanged(StreamHealth::Healthy)],
    );
    assert!(
        !text_present(&runtime, "Stream resumed"),
        "a cleared recovery banner must not reappear after a buffering-only dip"
    );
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
    assert!(!text_present(&runtime, "–:––"));
}

#[test]
fn engine_announced_current_wins_for_restart_add_to_queue_and_skipped_404() {
    let (mut runtime, executor, connector) = started();
    let tracks = default_tracks();
    let [first, second, third, ..] = tracks.as_slice() else {
        unreachable!("default album has at least three tracks");
    };

    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![
            PlaybackEvent::QueueChanged {
                current: Some(second.id.clone()),
                played: vec![first.id.clone()],
                upcoming: vec![third.id.clone()],
            },
            PlaybackEvent::TrackStarted(second.id.clone()),
            PlaybackEvent::Progress {
                position: std::time::Duration::from_secs(10),
            },
        ],
    );
    click(&mut runtime, super::super::view::PREVIOUS_KEY);
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![
            PlaybackEvent::QueueChanged {
                current: Some(second.id.clone()),
                played: vec![first.id.clone()],
                upcoming: vec![third.id.clone()],
            },
            PlaybackEvent::StreamHealthChanged(StreamHealth::Buffering),
        ],
    );
    assert!(text_present(&runtime, &second.title));
    assert!(!text_present(&runtime, &first.title));

    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::QueueChanged {
            current: Some(second.id.clone()),
            played: vec![first.id.clone()],
            upcoming: vec![third.id.clone()],
        }],
    );
    assert!(text_present(&runtime, &second.title));

    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![
            PlaybackEvent::TrackFailed {
                track: second.id.clone(),
                reason: loom_domain::TrackFailure::Unavailable,
            },
            PlaybackEvent::QueueChanged {
                current: Some(third.id.clone()),
                played: vec![first.id.clone(), second.id.clone()],
                upcoming: Vec::new(),
            },
            PlaybackEvent::StreamHealthChanged(StreamHealth::Interrupted(
                StreamInterruption::ConnectionLost,
            )),
        ],
    );
    assert!(text_present(&runtime, &third.title));
}

#[test]
fn waiting_for_requested_track_shows_zero_elapsed_and_saves_queue_without_duplicate() {
    let (mut runtime, executor, connector) = started();
    let tracks = default_tracks();
    let [first, second, third, ..] = tracks.as_slice() else {
        unreachable!("default album has at least three tracks");
    };
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::Progress {
            position: std::time::Duration::from_secs(42),
        }],
    );
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![
            PlaybackEvent::QueueChanged {
                current: Some(second.id.clone()),
                played: vec![first.id.clone()],
                upcoming: vec![third.id.clone()],
            },
            PlaybackEvent::StateChanged(PlaybackState::Paused),
            PlaybackEvent::StreamHealthChanged(StreamHealth::Interrupted(
                StreamInterruption::ConnectionLost,
            )),
        ],
    );
    let Some(current) = player(&runtime) else {
        unreachable!("player exists");
    };
    assert_eq!(&*current.elapsed.get(), "0:00");
    assert_eq!(
        current.played,
        vec![first.id.clone()],
        "played holds only track 0"
    );
    assert_eq!(
        current.requested,
        Some(second.id.clone()),
        "requested holds track 1"
    );

    runtime.update(|shell, _| shell.save_queue_before_close());
    crate::shell::test_support::pump(&mut runtime, &executor);
    let saved = connector.library.queue_saves().pop();
    assert_eq!(
        saved.as_ref().map(|queue| queue
            .tracks()
            .iter()
            .map(|track| track.id.clone())
            .collect::<Vec<_>>()),
        Some(vec![first.id.clone(), second.id.clone(), third.id.clone()])
    );
    assert_eq!(
        saved.as_ref().map(|queue| queue.position),
        Some(std::time::Duration::ZERO)
    );
}

#[test]
fn hovering_the_retry_pill_dims_the_whole_pill_and_border_layout_is_included() {
    let (mut runtime, executor, connector) = started();
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::StreamHealthChanged(
            StreamHealth::Interrupted(StreamInterruption::ConnectionLost),
        )],
    );
    let Some(([px, py, pw, ph], _)) = runtime.presented(STREAM_STATUS_KEY) else {
        unreachable!("status pill is presented");
    };
    assert!(
        pw > 0.0 && ph >= 26.0,
        "pill keeps full border layout height"
    );

    let normal_opacity = pill_opacity(&mut runtime);
    runtime.pointer_move(px + pw * 0.5, py + ph * 0.5);
    runtime.frame(0.5);
    let hovered_opacity = pill_opacity(&mut runtime);
    assert!(
        (normal_opacity - 1.0).abs() < 0.01,
        "pill starts opaque: normal={normal_opacity}"
    );
    assert!(
        hovered_opacity < 0.9,
        "hovering dims the whole pill: normal={normal_opacity} hovered={hovered_opacity}"
    );
}

fn pill_opacity(runtime: &mut rune::Runtime<crate::shell::Shell>) -> f32 {
    let mut stack = vec![1.0_f32];
    for command in runtime.frame_snapshot(0.0).snapshot.commands {
        match command {
            rune::PaintCommand::PushOpacityGroup(alpha) => {
                let top = stack.last().copied().unwrap_or(1.0);
                stack.push(top * alpha);
            }
            rune::PaintCommand::PushClip(_) | rune::PaintCommand::PushTransform(_) => {
                let top = stack.last().copied().unwrap_or(1.0);
                stack.push(top);
            }
            rune::PaintCommand::Pop => {
                if stack.len() > 1 {
                    stack.pop();
                }
            }
            rune::PaintCommand::Fill { key: Some(key), .. } if &*key == STREAM_STATUS_KEY => {
                return stack.last().copied().unwrap_or(1.0);
            }
            _ => {}
        }
    }
    1.0
}
