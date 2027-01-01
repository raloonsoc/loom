use std::sync::Arc;
use std::time::Duration;

use loom_audio::Command;
use loom_domain::{
    AudioCodec, BitDepth, DecodedFormat, Hertz, PlaybackEvent, PlaybackState, QueuePlacement,
    RepeatMode, Settings, ShuffleMode, TrackId,
};

use super::super::view::{BAR_KEY, PROGRESS_KEY, PROGRESS_STEP};
use super::super::{EVENT_POLL_INTERVAL, EVENTS_TASK};
use super::{
    FIRST_TRACK, default_tracks, deliver, last_command, other_tracks, player, runtime_with,
    started, text_present, tick,
};
use crate::ServerConnector;
use crate::fixtures::{FakeConnector, FakeLibrary, MemorySettings, saved_server};
use crate::shell::Screen;
use crate::shell::test_support::{pump, reset_view_renders, view_renders};

mod integration;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;
const HALF_TRACK_SECONDS: u64 = 90;

#[test]
fn playback_progress_does_not_rebuild_the_shell() {
    let (mut runtime, executor, connector) = started();
    for position in 0..1_000 {
        connector.emit(PlaybackEvent::Progress {
            position: Duration::from_millis(position * 42),
        });
    }
    reset_view_renders();
    tick(&mut runtime, &executor);
    runtime.frame(0.0);

    assert_eq!(view_renders(), 0);
    let Some(player) = player(&runtime) else {
        unreachable!("the browser has a player");
    };
    assert_eq!(player.position, Duration::from_millis(999 * 42));
    assert_eq!(&*player.elapsed.get(), "0:41");
}

#[test]
fn the_progress_line_moves_only_by_steps_that_show() {
    let (mut runtime, executor, connector) = started();
    let mut reported_at = |milliseconds| {
        deliver(
            &mut runtime,
            &executor,
            &connector,
            vec![PlaybackEvent::Progress {
                position: Duration::from_millis(milliseconds),
            }],
        );
        player(&runtime).map(|player| (player.position, player.progress.get()))
    };
    assert_eq!(
        reported_at(100),
        Some((Duration::from_millis(100), 0.0)),
        "a tenth of a second is less than a thousandth of the line"
    );
    assert!(reported_at(1_000).is_some_and(|(_, line)| line > PROGRESS_STEP));
}

#[test]
fn elapsed_text_changes_without_rebuilding_the_shell() {
    let (mut runtime, executor, connector) = started();
    reset_view_renders();
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::Progress {
            position: Duration::from_millis(500),
        }],
    );
    assert_eq!(view_renders(), 0);
    assert!(text_present(&runtime, "0:00"));
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::Progress {
            position: Duration::from_secs(1),
        }],
    );
    assert_eq!(view_renders(), 0);
    assert!(text_present(&runtime, "0:01"));
    assert!(!text_present(&runtime, "0:00"));
}

#[test]
fn dragging_progress_seeks_once_on_release_and_holds_the_handle() {
    let (mut runtime, executor, connector) = started();
    let Some(([x, y, width, height], _)) = runtime.presented(PROGRESS_KEY) else {
        unreachable!("the progress slider is visible");
    };
    let before = connector.player.commands().len();
    let y = y + height / 2.0;
    runtime.pointer_down(x + width * 0.25, y);
    runtime.frame(0.0);
    runtime.pointer_move(x + width * 0.5, y);
    runtime.frame(0.0);
    assert_eq!(connector.player.commands().len(), before);
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::Progress {
            position: Duration::from_secs(9),
        }],
    );
    let Some(current) = player(&runtime) else {
        unreachable!("the browser has a player");
    };
    assert!((current.progress.get() - 0.5).abs() < 0.001);

    runtime.pointer_up(x + width * 0.5, y);
    runtime.frame(0.0);
    assert_eq!(connector.player.commands().len(), before + 1);
    assert_eq!(
        connector.player.commands().last(),
        Some(&Command::Seek(Duration::from_secs(HALF_TRACK_SECONDS)))
    );
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::Progress {
            position: Duration::from_secs(HALF_TRACK_SECONDS / 2),
        }],
    );
    let Some(player) = player(&runtime) else {
        unreachable!("the browser has a player");
    };
    assert!((player.progress.get() - 0.25).abs() < 0.001);
}

#[test]
fn a_progress_event_queued_before_browser_close_changes_nothing() {
    let (mut runtime, executor, connector) = started();
    connector.emit(PlaybackEvent::Progress {
        position: Duration::from_secs(40),
    });
    executor.advance(EVENT_POLL_INTERVAL);
    runtime.state.screen = Screen::Connect(Box::default());
    reset_view_renders();
    runtime.frame(0.0);
    executor.run_pending();
    runtime.frame(0.0);

    assert_eq!(view_renders(), 0);
    assert!(player(&runtime).is_none());
    assert!(runtime.state.notice.is_none());
}

#[test]
fn stream_format_changes_rebuild_and_equal_ones_do_not() -> TestResult {
    let (mut runtime, executor, connector) = started();
    let track = TrackId::try_from(FIRST_TRACK)?;
    let format = DecodedFormat {
        codec: Some(AudioCodec::Flac),
        sample_rate: Some(Hertz::try_from(44_100)?),
        bit_depth: Some(BitDepth::try_from(16)?),
        surround: None,
    };
    reset_view_renders();
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::StreamFormat {
            track: track.clone(),
            format,
        }],
    );
    assert!(view_renders() > 0);
    reset_view_renders();
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::StreamFormat { track, format }],
    );
    assert_eq!(view_renders(), 0);
    Ok(())
}

#[test]
fn queue_events_keep_the_played_and_upcoming_tracks() {
    let (mut runtime, executor, connector) = started();
    let tracks = default_tracks();
    let Some(first) = tracks.first().map(|track| track.id.clone()) else {
        unreachable!("the fixture album has a track");
    };
    let Some(second) = tracks.get(1).map(|track| track.id.clone()) else {
        unreachable!("the fixture album has two tracks");
    };
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::QueueChanged {
            current: Some(first.clone()),
            played: vec![first.clone()],
            upcoming: vec![second.clone()],
        }],
    );
    let Some(player) = player(&runtime) else {
        unreachable!("the browser has a player");
    };
    assert_eq!(player.played, vec![first]);
    assert_eq!(player.upcoming, vec![second]);
}

#[test]
fn play_tracks_starts_the_queue_at_the_given_index() {
    let connector = Arc::new(FakeConnector::default());
    let store = Arc::new(MemorySettings::default());
    let (mut runtime, _) = runtime_with(&connector, &store, Settings::default(), None);
    let tracks = default_tracks();
    let Some(second) = tracks.get(1).map(|track| track.id.clone()) else {
        unreachable!("the fixture album has two tracks");
    };
    runtime.update(|shell, _| shell.play_tracks(tracks, 1));
    let Some(Command::Play(queue)) = last_command(&connector) else {
        unreachable!("play sends a queue");
    };
    assert_eq!(queue.current().map(|track| &track.id), Some(&second));
    assert_eq!(queue.shuffle_mode(), ShuffleMode::Off);
    assert_eq!(queue.repeat_mode(), RepeatMode::Off);
}

#[test]
fn play_next_and_add_to_queue_insert_or_start_playback() {
    let connector = Arc::new(FakeConnector::default());
    let store = Arc::new(MemorySettings::default());
    let (mut runtime, _) = runtime_with(&connector, &store, Settings::default(), None);
    let queued = other_tracks();
    let Some(first) = queued.first().map(|track| track.id.clone()) else {
        unreachable!("the fixture album has a track");
    };

    runtime.update(|shell, _| shell.add_to_queue(queued.clone()));
    let Some(Command::Play(queue)) = last_command(&connector) else {
        unreachable!("queueing while stopped starts playback");
    };
    assert_eq!(queue.current().map(|track| &track.id), Some(&first));

    let (mut runtime, _, connector) = started();
    runtime.update(|shell, _| shell.play_next(queued.clone()));
    assert_eq!(
        last_command(&connector),
        Some(Command::Insert {
            tracks: queued.clone(),
            placement: QueuePlacement::Next,
        })
    );
    assert!(player(&runtime).is_some_and(|player| {
        queued
            .iter()
            .all(|track| player.tracks.contains_key(&track.id))
    }));
    runtime.update(|shell, _| shell.add_to_queue(queued.clone()));
    assert_eq!(
        last_command(&connector),
        Some(Command::Insert {
            tracks: queued,
            placement: QueuePlacement::Last,
        })
    );
}

#[test]
fn shuffle_tracks_turns_shuffle_on_and_plays_the_queue_shuffled() {
    let connector = Arc::new(FakeConnector::default());
    let store = Arc::new(MemorySettings::default());
    let (mut runtime, _) = runtime_with(&connector, &store, Settings::default(), None);
    let tracks = default_tracks();
    let count = tracks.len();
    runtime.update(|shell, _| shell.shuffle_tracks(tracks));
    let Some(Command::Play(queue)) = last_command(&connector) else {
        unreachable!("shuffling starts a queue");
    };
    assert_eq!(queue.shuffle_mode(), ShuffleMode::On);
    assert_eq!(
        queue.upcoming().count() + usize::from(queue.current().is_some()),
        count
    );
    let Some(player) = player(&runtime) else {
        unreachable!("the browser has a player");
    };
    assert_eq!(player.shuffle, ShuffleMode::On);
}

#[test]
fn the_listener_stops_when_the_engine_channel_closes() {
    let (mut runtime, executor, connector) = started();
    assert!(executor.pending_named(EVENTS_TASK));
    let Some(server) = saved_server().ok() else {
        unreachable!("the fixture server is available");
    };
    let Ok(session) = connector.resume(server) else {
        unreachable!("the fixture session opens");
    };
    drop(session);
    executor.advance(EVENT_POLL_INTERVAL);
    pump(&mut runtime, &executor);
    assert!(
        !executor.pending_named(EVENTS_TASK),
        "the listener stops rescheduling after disconnect"
    );
}

#[test]
fn finishing_the_queue_hides_the_bar_and_clears_the_now_playing_track() {
    let (mut runtime, executor, connector) = started();
    let Some(second) = default_tracks().get(1).map(|track| track.id.clone()) else {
        unreachable!("the fixture album has two tracks");
    };
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::TrackStarted(second)],
    );
    assert!(runtime.presented(BAR_KEY).is_some());
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::QueueFinished],
    );
    assert!(runtime.presented(BAR_KEY).is_none());
    let Some(player) = player(&runtime) else {
        unreachable!("the browser keeps its player");
    };
    assert!(player.current().is_none());
}

#[test]
fn starting_a_track_loads_its_cover_for_the_bar() -> TestResult {
    let connector = Arc::new(FakeConnector::with_library(FakeLibrary::with_track_covers()));
    let store = Arc::new(MemorySettings::default());
    let (mut runtime, executor) = runtime_with(&connector, &store, Settings::default(), None);
    let mut tracks = default_tracks();
    let Some(track) = tracks.first_mut() else {
        unreachable!("the fixture album has a track");
    };
    let id = track.id.clone();
    track.cover_art = Some(FakeLibrary::track_cover(&id)?);
    let cover = track.cover_art.clone();
    connector.emit(PlaybackEvent::TrackStarted(id));
    connector.emit(PlaybackEvent::StateChanged(PlaybackState::Playing));
    runtime.update(move |shell, _| shell.play_tracks(tracks, 0));
    tick(&mut runtime, &executor);
    runtime.frame(0.0);
    let Some(cover) = cover else {
        unreachable!("the fixture track has a cover");
    };
    let loaded = runtime
        .state
        .browser()
        .is_some_and(|browser| browser.covers.image(&cover).is_some());
    assert!(loaded, "the bar loads the track cover");
    Ok(())
}
