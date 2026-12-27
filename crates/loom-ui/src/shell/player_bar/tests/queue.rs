use std::sync::Arc;
use std::time::{Duration, SystemTime};

use loom_audio::Command;
use loom_domain::{
    AlbumId, PlaybackEvent, PlaybackQueue, PlaybackState, QueuePlacement, SavedQueue, Settings,
    Track, TrackId,
};
use rune::{CloseResponse, Runtime};

use super::super::queue_sync::{QUEUE_SAVE_INTERVAL, RESTORE_QUEUE_TASK};
use super::super::view::TOGGLE_KEY;
use super::{deliver, last_command, other_tracks, play_first, player, started, tick};
use crate::ServerConnector;
use crate::background::Change;
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeConnector, FakeLibrary, saved_server};
use crate::shell::library::open_session;
use crate::shell::saves::SAVE_WORKER_TASK;
use crate::shell::sidebar::LibraryView;
use crate::shell::test_support::{click, library_runtime, pump, settle};
use crate::shell::{Page, Shell};

const ALBUM: &str = "album-0";
const FOURTH_TRACK: usize = 3;
const SAVED_AT: Duration = Duration::from_secs(135);
const LISTENED: Duration = Duration::from_secs(50);
const CLOSED_AT: Duration = Duration::from_secs(135);

fn album_tracks() -> Vec<Track> {
    let Ok(album) = AlbumId::try_from(ALBUM) else {
        unreachable!("the fixture album id is valid");
    };
    let Ok(tracks) = FakeLibrary::tracks(&album) else {
        unreachable!("the fixture album loads its tracks");
    };
    tracks
}

fn mix_track(number: usize) -> TrackId {
    let Ok(id) = TrackId::try_from(format!("{ALBUM}-track-{number}")) else {
        unreachable!("the fixture track id is valid");
    };
    id
}

fn saved_album() -> SavedQueue {
    let Ok(saved) = SavedQueue::new(album_tracks(), FOURTH_TRACK, SAVED_AT) else {
        unreachable!("the fixture saved queue is valid");
    };
    saved
}

fn manual(connector: &Arc<FakeConnector>) -> (Runtime<Shell>, Arc<ManualExecutor>) {
    let shared = Arc::clone(connector) as Arc<dyn ServerConnector>;
    let Some((runtime, executor)) = library_runtime(shared, Settings::default()) else {
        unreachable!("the test setup is available");
    };
    (runtime, executor)
}

#[test]
fn a_saved_queue_is_restored_paused_at_its_track_and_position() {
    let saved = saved_album();
    let connector = Arc::new(FakeConnector::with_library(FakeLibrary::with_server_queue(
        saved.clone(),
    )));
    let (mut runtime, executor) = manual(&connector);
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    assert_eq!(
        connector.player.commands().first(),
        Some(&Command::Cue {
            queue: PlaybackQueue::from(saved),
            position: SAVED_AT,
        })
    );
    let (fourth, first, second, third, fifth) = (
        mix_track(FOURTH_TRACK),
        mix_track(0),
        mix_track(1),
        mix_track(2),
        mix_track(4),
    );
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![
            PlaybackEvent::QueueChanged {
                current: Some(fourth.clone()),
                played: vec![first, second, third],
                upcoming: vec![fifth],
            },
            PlaybackEvent::StateChanged(PlaybackState::Loading),
            PlaybackEvent::TrackStarted(fourth.clone()),
            PlaybackEvent::Progress { position: SAVED_AT },
            PlaybackEvent::StateChanged(PlaybackState::Paused),
        ],
    );
    let Some(current) = player(&runtime) else {
        unreachable!("the browser has a player");
    };
    assert_eq!(
        (current.now.clone(), current.position, current.state),
        (Some(fourth), SAVED_AT, PlaybackState::Paused)
    );
    assert!(
        connector.library.scrobbles().is_empty(),
        "a restored track is not announced before it plays"
    );

    click(&mut runtime, TOGGLE_KEY);
    assert_eq!(last_command(&connector), Some(Command::Resume));
}

#[test]
fn nothing_is_cued_when_the_server_has_no_queue() {
    let connector = Arc::new(FakeConnector::default());
    let (mut runtime, executor) = manual(&connector);
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    assert!(
        !connector
            .player
            .commands()
            .iter()
            .any(|command| matches!(command, Command::Cue { .. }))
    );
}

#[test]
fn queue_changes_save_the_whole_queue_with_the_current_track() {
    let (mut runtime, executor, connector) = started();
    let (first, second, third, fourth, fifth) = (
        mix_track(0),
        mix_track(1),
        mix_track(2),
        mix_track(3),
        mix_track(4),
    );

    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![
            PlaybackEvent::QueueChanged {
                current: Some(second.clone()),
                played: vec![first],
                upcoming: vec![third, fourth, fifth],
            },
            PlaybackEvent::StateChanged(PlaybackState::Loading),
            PlaybackEvent::TrackStarted(second.clone()),
            PlaybackEvent::Progress {
                position: Duration::ZERO,
            },
            PlaybackEvent::StateChanged(PlaybackState::Playing),
        ],
    );

    let last = connector.library.queue_saves().pop();
    let Some(last) = last else {
        unreachable!("the queue was saved");
    };
    assert_eq!(last.tracks().len(), 5);
    assert_eq!(last.current(), 1);
    assert_eq!(
        last.tracks().get(last.current()).map(|track| &track.id),
        Some(&second)
    );
}

#[test]
fn playing_saves_the_position_periodically() {
    let (mut runtime, executor, connector) = started();
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::Progress { position: LISTENED }],
    );

    executor.advance(QUEUE_SAVE_INTERVAL);
    pump(&mut runtime, &executor);
    runtime.frame(0.0);

    assert_eq!(
        connector
            .library
            .queue_saves()
            .last()
            .map(|saved| saved.position),
        Some(LISTENED)
    );
}

#[test]
fn closing_saves_the_queue_at_the_current_position_before_going_idle() {
    let (mut runtime, executor, connector) = started();
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::Progress {
            position: CLOSED_AT,
        }],
    );
    let saves_before = connector.library.queue_saves().len();
    executor.hold(SAVE_WORKER_TASK);

    assert_eq!(runtime.request_close(), CloseResponse::Defer);
    assert_eq!(connector.library.queue_saves().len(), saves_before);

    executor.release();
    pump(&mut runtime, &executor);
    runtime.frame(0.0);

    let saves = connector.library.queue_saves();
    assert_eq!(saves.len(), saves_before + 1);
    assert_eq!(saves.last().map(|saved| saved.position), Some(CLOSED_AT));
}

#[test]
fn an_in_flight_queue_save_cannot_overwrite_the_close_save() {
    let (mut runtime, executor, connector) = started();
    let before = connector.library.queue_saves();
    executor.hold(SAVE_WORKER_TASK);
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![
            PlaybackEvent::Progress { position: LISTENED },
            PlaybackEvent::QueueChanged {
                current: Some(mix_track(0)),
                played: Vec::new(),
                upcoming: vec![mix_track(1)],
            },
        ],
    );
    assert_eq!(
        connector.library.queue_saves(),
        before,
        "the queue save waits in the save worker"
    );
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::Progress {
            position: CLOSED_AT,
        }],
    );
    assert_eq!(runtime.request_close(), CloseResponse::Defer);

    executor.release();
    pump(&mut runtime, &executor);
    runtime.frame(0.0);

    assert_eq!(
        connector
            .library
            .queue_saves()
            .last()
            .map(|saved| saved.position),
        Some(CLOSED_AT),
        "the close save runs after the in-flight one"
    );
}

#[test]
fn closing_with_nothing_playing_saves_no_queue() {
    let connector = Arc::new(FakeConnector::default());
    let (mut runtime, executor) = manual(&connector);
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    assert_eq!(runtime.request_close(), CloseResponse::Close);
    assert_eq!(connector.library.queue_saves(), Vec::new());
}

#[test]
fn a_local_queue_started_before_the_saved_queue_arrives_wins() {
    let connector = Arc::new(FakeConnector::with_library(FakeLibrary::with_server_queue(
        saved_album(),
    )));
    let (mut runtime, executor) = manual(&connector);
    executor.hold(RESTORE_QUEUE_TASK);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert!(
        !connector
            .player
            .commands()
            .iter()
            .any(|command| matches!(command, Command::Cue { .. }))
    );

    play_first(&mut runtime, &connector, PlaybackState::Playing);
    tick(&mut runtime, &executor);
    executor.release();
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    assert!(
        !connector
            .player
            .commands()
            .iter()
            .any(|command| matches!(command, Command::Cue { .. })),
        "the saved queue does not replace the local one"
    );
    let Some(current) = player(&runtime) else {
        unreachable!("the browser has a player");
    };
    assert_eq!(current.now, Some(mix_track(0)));
    assert_eq!(current.state, PlaybackState::Playing);
}

#[test]
fn a_restore_that_arrives_before_the_first_event_does_not_replace_a_local_play() {
    let connector = Arc::new(FakeConnector::with_library(FakeLibrary::with_server_queue(
        saved_album(),
    )));
    let (mut runtime, executor) = manual(&connector);
    executor.hold(RESTORE_QUEUE_TASK);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let local = album_tracks();
    runtime.update(move |shell, _| shell.play_tracks(local, 0));

    executor.release();
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    assert!(
        !connector
            .player
            .commands()
            .iter()
            .any(|command| matches!(command, Command::Cue { .. })),
        "the saved queue never cues over the local play"
    );
    assert!(matches!(
        connector.player.commands().last(),
        Some(Command::Play(_))
    ));
}

#[test]
fn the_restore_reply_never_applies_after_a_server_switch() {
    let connector = Arc::new(FakeConnector::with_library(FakeLibrary::with_server_queue(
        saved_album(),
    )));
    let (mut runtime, executor) = manual(&connector);
    executor.hold(RESTORE_QUEUE_TASK);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let Some(old_owner) = runtime.state.browser().map(|browser| browser.id) else {
        unreachable!("the browser is open");
    };

    let second = Arc::new(FakeConnector::default());
    let Ok(server) = saved_server() else {
        unreachable!("the fixture server is available");
    };
    let Ok(session) = second.resume(server) else {
        unreachable!("the fixture session resumes");
    };
    runtime.update(move |shell, _| {
        open_session(
            shell,
            session,
            Page::Library(LibraryView::Albums),
            SystemTime::UNIX_EPOCH,
        );
    });
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let Some(new_owner) = runtime.state.browser().map(|browser| browser.id) else {
        unreachable!("the new browser is open");
    };
    assert_ne!(old_owner, new_owner);

    executor.release();
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    assert!(
        !second
            .player
            .commands()
            .iter()
            .any(|command| matches!(command, Command::Cue { .. })),
        "the previous server's saved queue is dropped"
    );
    let stale = saved_album();
    runtime.update(move |shell, _| {
        assert_eq!(
            shell.finish_restore_queue(old_owner, Ok(Some(stale))),
            Change::Silent
        );
    });
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert!(
        !second
            .player
            .commands()
            .iter()
            .any(|command| matches!(command, Command::Cue { .. })),
        "the previous server's saved queue never reaches the new player"
    );
}

#[test]
fn queueing_tracks_during_playback_does_not_interrupt_the_current_track() {
    let (mut runtime, _executor, connector) = started();
    let queued = other_tracks();
    let before = connector.player.commands().len();

    runtime.update(|shell, _| shell.play_next(queued.clone()));

    assert_eq!(
        last_command(&connector),
        Some(Command::Insert {
            tracks: queued,
            placement: QueuePlacement::Next,
        })
    );
    assert!(
        !connector
            .player
            .commands()
            .iter()
            .skip(before)
            .any(|command| matches!(command, Command::Play(_))),
        "queue edits do not restart playback"
    );
    let Some(current) = player(&runtime) else {
        unreachable!("the browser has a player");
    };
    assert_eq!(current.now, Some(mix_track(0)));
    assert_eq!(current.state, PlaybackState::Playing);
}

#[test]
fn restoring_the_queue_runs_off_the_ui_thread() {
    let connector = Arc::new(FakeConnector::with_library(FakeLibrary::with_server_queue(
        saved_album(),
    )));
    let (mut runtime, executor) = manual(&connector);
    executor.hold(RESTORE_QUEUE_TASK);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert!(
        connector.player.commands().is_empty(),
        "no playback command while the queue request is pending"
    );

    executor.release();
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert!(matches!(
        connector.player.commands().first(),
        Some(Command::Cue { .. })
    ));
}
