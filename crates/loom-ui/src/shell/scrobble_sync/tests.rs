use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

use loom_cache::{CacheError, PendingScrobble, PendingScrobbleId};
use loom_domain::{LibraryCopy, PlaybackEvent, PlaybackState, Settings, Submission, TrackId};
use rune::Runtime;

use super::{SCROBBLE_FLUSH_TASK, SCROBBLE_RETRY_INTERVAL};
use crate::KeptLibrary;
use crate::ScrobbleBacklog;
use crate::ServerConnector;
use crate::ServerLink;
use crate::Session;
use crate::SettingsStore;
use crate::background::manual::ManualExecutor;
use crate::fixtures::{
    FakeConnector, FakeLibrary, MemoryBacklog, MemoryHistory, MemoryLyricsIndex,
    MemoryPlaylistCovers, MemoryPlaylistSorts, MemorySettings, empty_copy, saved_server,
};
use crate::shell::library::open_session;
use crate::shell::player_bar::tests::{deliver, play_first, runtime_with, tick};
use crate::shell::test_support::{manual_runtime, pump};
use crate::shell::{Shell, Startup};
use crate::{LibraryView, MusicLibrary, Page};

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

#[derive(Default)]
struct CountingBacklog {
    inner: MemoryBacklog,
    pending_calls: AtomicUsize,
}

impl CountingBacklog {
    fn pending_calls(&self) -> usize {
        self.pending_calls.load(Ordering::SeqCst)
    }
}

impl ScrobbleBacklog for CountingBacklog {
    fn keep(&self, track: &TrackId, started_at: SystemTime) -> Result<(), CacheError> {
        self.inner.keep(track, started_at)
    }

    fn pending(&self) -> Result<Vec<PendingScrobble>, CacheError> {
        self.pending_calls.fetch_add(1, Ordering::SeqCst);
        self.inner.pending()
    }

    fn remove(&self, id: PendingScrobbleId) -> Result<(), CacheError> {
        self.inner.remove(id)
    }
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

#[test]
fn a_flush_requested_while_sending_runs_after_the_first_finishes() {
    let backlog = Arc::new(CountingBacklog::default());
    assert!(
        backlog
            .keep(&track_id(TRACKS[0]), SystemTime::UNIX_EPOCH)
            .is_ok()
    );
    assert!(
        backlog
            .keep(&track_id(TRACKS[1]), SystemTime::UNIX_EPOCH)
            .is_ok()
    );
    let library = Arc::new(FakeLibrary::default());
    let Ok(server) = saved_server() else {
        unreachable!("the fixture server is available");
    };
    let session = Session {
        kept: KeptLibrary::new(empty_copy(), server.id.clone()),
        covers: None,
        copy: LibraryCopy::default(),
        link: ServerLink::Connected,
        server,
        library: Arc::clone(&library) as Arc<dyn MusicLibrary>,
        playback: None,
        backlog: Arc::clone(&backlog) as Arc<dyn ScrobbleBacklog>,
        history: Arc::default() as Arc<MemoryHistory>,
        lyrics: Arc::new(MemoryLyricsIndex::default()),
        playlist_covers: Arc::new(MemoryPlaylistCovers::default()),
        playlist_sorts: Arc::new(MemoryPlaylistSorts::default()),
    };
    let connector: Arc<dyn ServerConnector> = Arc::new(FakeConnector::default());
    let store: Arc<dyn SettingsStore> = Arc::new(MemorySettings::default());
    let startup = Startup {
        saved_server: None,
        settings: Settings::default(),
        output_device: None,
        updater: None,
        media: None,
    };
    let (mut runtime, executor) = manual_runtime(startup, connector, store);
    executor.hold(SCROBBLE_FLUSH_TASK);
    runtime.update(|shell, _| {
        open_session(
            shell,
            session,
            Page::Library(LibraryView::Albums),
            SystemTime::UNIX_EPOCH,
        );
    });
    pump(&mut runtime, &executor);
    assert_eq!(backlog.pending_calls(), 0);

    let owner = runtime.state.browser().map(|browser| browser.id);
    let Some(owner) = owner else {
        unreachable!("the library is open");
    };
    runtime.update(|shell, _| {
        let Some(browser) = shell.browser_owned_mut(owner) else {
            unreachable!("the library is open");
        };
        browser.scrobbles.report(
            track_id(TRACKS[2]),
            Submission::Played {
                started_at: SystemTime::UNIX_EPOCH,
            },
        );
    });
    executor.run_pending();
    runtime.frame(0.0);
    assert_eq!(backlog.pending_calls(), 0);

    executor.release();
    assert_eq!(backlog.pending_calls(), 1);
    runtime.frame(0.0);
    pump(&mut runtime, &executor);
    runtime.frame(0.0);

    assert_eq!(backlog.pending_calls(), 2);
    assert_eq!(backlog.inner.plays(), Vec::new());
    assert_eq!(library.scrobbles().len(), 3);
}
