mod backdrop;
mod bar;
mod bar_press;
mod bookmarks;
mod escape;
mod history;
mod increased_contrast;
mod media;
mod modes;
mod output;
mod playback;
mod queue;
mod scrobbling;
mod shortcuts;
mod up_next;
mod volume;

use std::sync::Arc;
use std::time::{Duration, SystemTime};

use loom_audio::Command;
use loom_domain::{AlbumId, OutputDeviceId, PlaybackEvent, PlaybackState, Settings, Track};
use rune::{Env, Key, KeyEvent, KeyPlatform, Mods, Runtime};

use super::{Player, Shell};
use crate::ServerConnector;
use crate::SettingsStore;
use crate::background::Executor;
pub(super) use crate::background::manual::EVENT_POLL_INTERVAL;
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeConnector, FakeLibrary, MemorySettings, saved_server};
use crate::shell::test_support::{pump, settle};
use crate::shell::{INITIAL_SIZE, Startup, app_with_executor};

type Started = (Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>);

pub(super) const FIRST_TRACK: &str = "album-0-track-0";
pub(super) const SECOND_TRACK: &str = "album-0-track-1";
pub(super) const OTHER_ALBUM: &str = "album-1";

pub(super) fn clocked_runtime(library: FakeLibrary, settings: Settings) -> Started {
    let connector = Arc::new(FakeConnector::with_library(library));
    let store = Arc::new(MemorySettings::default());
    let (mut runtime, executor) = runtime_with(&connector, &store, settings, None);
    runtime.set_wall_time(SystemTime::UNIX_EPOCH);
    runtime.window_focus(true);
    (runtime, executor, connector)
}

pub(super) fn advance(runtime: &mut Runtime<Shell>, executor: &ManualExecutor, delta: Duration) {
    runtime.frame(delta.as_secs_f64());
    executor.advance(delta);
    pump(runtime, executor);
    runtime.frame(0.0);
}

pub(super) fn start_track(
    runtime: &mut Runtime<Shell>,
    connector: &FakeConnector,
    tracks: Vec<Track>,
) {
    let Some(track) = tracks.first().map(|track| track.id.clone()) else {
        unreachable!("the fixture album has a track");
    };
    runtime.update(move |shell, _| shell.play_tracks(tracks, 0));
    connector.emit(PlaybackEvent::TrackStarted(track));
    connector.emit(PlaybackEvent::StateChanged(PlaybackState::Playing));
}

pub(super) fn default_tracks() -> Vec<Track> {
    let Ok(album) = AlbumId::try_from("album-0") else {
        unreachable!("the fixture album id is valid");
    };
    let Ok(tracks) = FakeLibrary::tracks(&album) else {
        unreachable!("the fixture album loads its tracks");
    };
    tracks
}

pub(super) fn other_tracks() -> Vec<Track> {
    let Ok(album) = AlbumId::try_from(OTHER_ALBUM) else {
        unreachable!("the fixture album id is valid");
    };
    let Ok(tracks) = FakeLibrary::tracks(&album) else {
        unreachable!("the fixture album loads its tracks");
    };
    tracks
}

pub(in crate::shell) fn runtime_with(
    connector: &Arc<FakeConnector>,
    store: &Arc<MemorySettings>,
    settings: Settings,
    output_device: Option<OutputDeviceId>,
) -> (Runtime<Shell>, Arc<ManualExecutor>) {
    let Ok(server) = saved_server() else {
        unreachable!("the fixture server is available");
    };
    let executor = Arc::new(ManualExecutor::new());
    let app = app_with_executor(
        Startup {
            saved_server: Some(server),
            settings,
            output_device,
            updater: None,
            media: None,
        },
        Arc::clone(connector) as Arc<dyn ServerConnector>,
        Arc::clone(store) as Arc<dyn SettingsStore>,
        Arc::clone(&executor) as Arc<dyn Executor>,
    );
    let mut runtime = app.headless_runtime(INITIAL_SIZE, Env::default());
    runtime.set_key_platform(KeyPlatform::Mac);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    (runtime, executor)
}

pub(in crate::shell) fn tick(runtime: &mut Runtime<Shell>, executor: &ManualExecutor) {
    executor.advance(EVENT_POLL_INTERVAL);
    pump(runtime, executor);
}

pub(in crate::shell) fn play_first(
    runtime: &mut Runtime<Shell>,
    connector: &FakeConnector,
    state: PlaybackState,
) {
    let tracks = default_tracks();
    let Some(track) = tracks.first().map(|track| track.id.clone()) else {
        unreachable!("the fixture album has a track");
    };
    runtime.update(|shell, _| shell.play_tracks(tracks, 0));
    connector.emit(PlaybackEvent::TrackStarted(track));
    connector.emit(PlaybackEvent::StateChanged(state));
}

pub(super) fn started() -> Started {
    let connector = Arc::new(FakeConnector::default());
    let store = Arc::new(MemorySettings::default());
    let (mut runtime, executor) = runtime_with(&connector, &store, Settings::default(), None);
    play_first(&mut runtime, &connector, PlaybackState::Playing);
    tick(&mut runtime, &executor);
    runtime.frame(0.0);
    (runtime, executor, connector)
}

pub(in crate::shell) fn deliver(
    runtime: &mut Runtime<Shell>,
    executor: &ManualExecutor,
    connector: &FakeConnector,
    events: Vec<PlaybackEvent>,
) {
    for event in events {
        connector.emit(event);
    }
    tick(runtime, executor);
    runtime.frame(0.0);
}

pub(super) fn last_command(connector: &FakeConnector) -> Option<Command> {
    connector.player.commands().pop()
}

pub(super) fn player(runtime: &Runtime<Shell>) -> Option<&Player> {
    runtime.state.player()
}

pub(super) fn text_present(runtime: &Runtime<Shell>, expected: &str) -> bool {
    runtime
        .elements()
        .iter()
        .any(|element| element.text.as_deref() == Some(expected))
}

pub(super) fn element_label(runtime: &Runtime<Shell>, key: &str) -> Option<String> {
    runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
        .and_then(|element| element.label)
}

pub(super) fn press(runtime: &mut Runtime<Shell>, key: Key, mods: Mods) {
    runtime.key(KeyEvent { key, mods });
    runtime.frame(0.0);
}

pub(super) fn covered_tracks() -> Vec<Track> {
    let mut tracks = default_tracks();
    for track in &mut tracks {
        track.cover_art = FakeLibrary::track_cover(&track.id).ok();
    }
    tracks
}
