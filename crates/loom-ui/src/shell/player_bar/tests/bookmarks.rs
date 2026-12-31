use std::sync::Arc;
use std::time::{Duration, SystemTime};

use loom_audio::Command;
use loom_domain::{AlbumId, Bookmark, PlaybackEvent, PlaybackState, Track, TrackId};
use rune::Runtime;

use super::super::bookmarks::{BOOKMARK_LOOKUP_TASK, RESUME_ID};
use super::super::view::{BAR_KEY, EXPAND_KEY};
use super::{deliver, last_command, player, tick};
use crate::ServerConnector;
use crate::background::Change;
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeConnector, FakeLibrary, saved_server};
use crate::shell::library::open_session;
use crate::shell::saves::SAVE_WORKER_TASK;
use crate::shell::sidebar::LibraryView;
use crate::shell::test_support::{
    albums_settings, click, library_runtime, open_library, pump, settle,
};
use crate::shell::{Page, Shell};

const SMALL_WINDOW: (f32, f32) = (940.0, 700.0);
const ALBUM: &str = "album-0";
const MIX: &str = "album-0-track-0";
const MIX_LENGTH: Duration = Duration::from_hours(2);
const STOPPED_AT: Duration = Duration::from_secs(47 * 60 + 10);
const WRITTEN_AT: Duration = Duration::from_secs(47 * 60 + 20);
const AT_THE_END: Duration = Duration::from_hours(2);

fn mix_track(number: usize) -> Track {
    let Ok(album) = AlbumId::try_from(ALBUM) else {
        unreachable!("the fixture album id is valid");
    };
    let Ok(tracks) = FakeLibrary::tracks(&album) else {
        unreachable!("the fixture album loads its tracks");
    };
    let Some(mut track) = tracks.into_iter().nth(number) else {
        unreachable!("the fixture album has the track");
    };
    track.duration = Some(MIX_LENGTH);
    track
}

fn mix_at(position: Duration) -> Bookmark {
    let Ok(track) = TrackId::try_from(MIX) else {
        unreachable!("the fixture track id is valid");
    };
    Bookmark { track, position }
}

fn play_mix(library: FakeLibrary) -> (Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>) {
    let Some((mut runtime, executor, connector)) = open_library(library, albums_settings()) else {
        unreachable!("the test setup is available");
    };
    let mix = mix_track(0);
    let id = mix.id.clone();
    runtime.update(move |shell, _| shell.play_tracks(vec![mix], 0));
    connector.emit(PlaybackEvent::TrackStarted(id));
    connector.emit(PlaybackEvent::StateChanged(PlaybackState::Playing));
    tick(&mut runtime, &executor);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    (runtime, executor, connector)
}

pub(super) fn bookmarked_mix() -> (Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>) {
    play_mix(FakeLibrary::with_bookmark(mix_at(STOPPED_AT)))
}

#[test]
fn pausing_a_long_mix_bookmarks_the_position() {
    let (mut runtime, executor, connector) = play_mix(FakeLibrary::default());

    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![
            PlaybackEvent::Progress {
                position: STOPPED_AT,
            },
            PlaybackEvent::StateChanged(PlaybackState::Paused),
        ],
    );

    assert_eq!(
        connector.library.extras.saved_bookmarks(),
        vec![mix_at(STOPPED_AT)]
    );
}

#[test]
fn replaying_a_bookmarked_mix_offers_to_resume_there() {
    let (mut runtime, _executor, connector) =
        play_mix(FakeLibrary::with_bookmark(mix_at(STOPPED_AT)));

    assert_eq!(
        player(&runtime).and_then(|player| player.bookmarks.offer.clone()),
        Some(mix_at(STOPPED_AT))
    );
    click(&mut runtime, RESUME_ID);

    assert_eq!(last_command(&connector), Some(Command::Seek(STOPPED_AT)));
    assert_eq!(
        player(&runtime).and_then(|player| player.bookmarks.offer.clone()),
        None
    );
}

#[test]
fn the_offer_to_resume_fits_in_a_small_window() {
    let (mut runtime, _executor, _connector) =
        play_mix(FakeLibrary::with_bookmark(mix_at(STOPPED_AT)));
    runtime.set_viewport(SMALL_WINDOW, 1.0);
    settle(&mut runtime);
    let [Some(bar), Some(expand), Some(_)] =
        [BAR_KEY, EXPAND_KEY, RESUME_ID].map(|key| runtime.presented(key).map(|(rect, _)| rect))
    else {
        unreachable!("the bar offers to resume");
    };

    assert!(
        expand[0] + expand[2] <= bar[0] + bar[2],
        "{expand:?} in {bar:?}"
    );
}

#[test]
fn restarting_the_same_bookmarked_track_hides_the_offer() {
    let (mut runtime, executor, connector) =
        play_mix(FakeLibrary::with_bookmark(mix_at(STOPPED_AT)));
    assert!(runtime.presented(RESUME_ID).is_some());
    executor.hold(BOOKMARK_LOOKUP_TASK);

    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::TrackStarted(mix_track(0).id)],
    );

    assert_eq!(
        player(&runtime).and_then(|player| player.bookmarks.offer.clone()),
        None
    );
    assert!(
        runtime.presented(RESUME_ID).is_none(),
        "clearing the offer redraws the bar"
    );
    executor.release();
}

#[test]
fn finishing_a_mix_removes_its_bookmark() {
    let (mut runtime, executor, connector) =
        play_mix(FakeLibrary::with_bookmark(mix_at(STOPPED_AT)));

    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![
            PlaybackEvent::Progress {
                position: AT_THE_END,
            },
            PlaybackEvent::QueueFinished,
        ],
    );

    assert_eq!(connector.library.extras.saved_bookmarks(), Vec::new());
}

#[test]
fn a_server_without_bookmarks_offers_nothing() {
    let (runtime, _executor, _connector) = play_mix(FakeLibrary::without_bookmarks());

    assert!(runtime.presented(RESUME_ID).is_none());
    assert_eq!(
        player(&runtime).and_then(|player| player.bookmarks.offer.clone()),
        None
    );
}

#[test]
fn bookmark_writes_stay_in_order_so_a_finish_is_not_resurrected() {
    let (mut runtime, executor, connector) =
        play_mix(FakeLibrary::with_bookmark(mix_at(STOPPED_AT)));
    executor.hold(SAVE_WORKER_TASK);

    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![
            PlaybackEvent::Progress {
                position: WRITTEN_AT,
            },
            PlaybackEvent::StateChanged(PlaybackState::Paused),
        ],
    );
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![
            PlaybackEvent::Progress {
                position: AT_THE_END,
            },
            PlaybackEvent::QueueFinished,
        ],
    );
    assert_eq!(
        connector.library.extras.saved_bookmarks(),
        vec![mix_at(STOPPED_AT)],
        "the writes wait in order behind the save worker"
    );

    executor.release();
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(
        connector.library.extras.saved_bookmarks(),
        Vec::new(),
        "finished mix deletes its bookmark after the earlier save"
    );
}

#[test]
fn loading_and_writing_bookmarks_runs_off_the_ui_thread() {
    let connector = Arc::new(FakeConnector::with_library(FakeLibrary::with_bookmark(
        mix_at(STOPPED_AT),
    )));
    let shared = Arc::clone(&connector) as Arc<dyn ServerConnector>;
    let Some((mut runtime, executor)) = library_runtime(shared, albums_settings()) else {
        unreachable!("the test setup is available");
    };
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let mix = mix_track(0);
    let id = mix.id.clone();
    runtime.update(move |shell, _| shell.play_tracks(vec![mix], 0));
    executor.hold(BOOKMARK_LOOKUP_TASK);
    connector.emit(PlaybackEvent::TrackStarted(id));
    connector.emit(PlaybackEvent::StateChanged(PlaybackState::Playing));
    tick(&mut runtime, &executor);
    assert_eq!(
        player(&runtime).and_then(|player| player.bookmarks.offer.clone()),
        None,
        "the lookup has not run yet"
    );
    executor.release();
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(
        player(&runtime).and_then(|player| player.bookmarks.offer.clone()),
        Some(mix_at(STOPPED_AT))
    );

    executor.hold(SAVE_WORKER_TASK);
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![
            PlaybackEvent::Progress {
                position: WRITTEN_AT,
            },
            PlaybackEvent::StateChanged(PlaybackState::Paused),
        ],
    );
    assert_eq!(
        connector.library.extras.saved_bookmarks(),
        vec![mix_at(STOPPED_AT)],
        "the write has not run yet"
    );
    executor.release();
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(
        connector.library.extras.saved_bookmarks(),
        vec![mix_at(WRITTEN_AT)]
    );
}

#[test]
fn a_late_bookmark_reply_after_a_server_switch_is_dropped() {
    let connector = Arc::new(FakeConnector::with_library(FakeLibrary::with_bookmark(
        mix_at(STOPPED_AT),
    )));
    let shared = Arc::clone(&connector) as Arc<dyn ServerConnector>;
    let Some((mut runtime, executor)) = library_runtime(shared, albums_settings()) else {
        unreachable!("the test setup is available");
    };
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let old_owner = runtime.state.browser().map(|browser| browser.id);
    let Some(old_owner) = old_owner else {
        unreachable!("the browser is open");
    };
    let mix = mix_track(0);
    let id = mix.id.clone();
    runtime.update(move |shell, _| shell.play_tracks(vec![mix], 0));
    executor.hold(BOOKMARK_LOOKUP_TASK);
    connector.emit(PlaybackEvent::TrackStarted(id.clone()));
    connector.emit(PlaybackEvent::StateChanged(PlaybackState::Playing));
    tick(&mut runtime, &executor);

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
    let new_owner = runtime.state.browser().map(|browser| browser.id);
    let Some(new_owner) = new_owner else {
        unreachable!("the new browser is open");
    };
    assert_ne!(old_owner, new_owner);
    let next_mix = mix_track(0);
    runtime.update(move |shell, _| shell.play_tracks(vec![next_mix], 0));
    second.emit(PlaybackEvent::TrackStarted(id));
    second.emit(PlaybackEvent::StateChanged(PlaybackState::Playing));
    tick(&mut runtime, &executor);

    let late = mix_track(0);
    runtime.update(move |shell, _| {
        assert_eq!(
            shell.finish_bookmark_lookup(old_owner, &late, Ok(vec![mix_at(STOPPED_AT)])),
            Change::Silent
        );
    });
    runtime.frame(0.0);
    assert_eq!(
        player(&runtime).and_then(|player| player.bookmarks.offer.clone()),
        None
    );

    let other = mix_track(1);
    let other_id = other.id.clone();
    let other_bookmark = Bookmark {
        track: other_id,
        position: STOPPED_AT,
    };
    runtime.update(move |shell, _| {
        assert_eq!(
            shell.finish_bookmark_lookup(new_owner, &other, Ok(vec![other_bookmark])),
            Change::Silent
        );
    });
    assert_eq!(
        player(&runtime).and_then(|player| player.bookmarks.offer.clone()),
        None
    );
}
