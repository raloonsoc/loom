use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use loom_domain::{AlbumId, NowPlaying, PlaybackState, ServerId, Settings};
use rune::Runtime;

use super::{MEDIA_ARTWORK_TASK, MediaUpdate, artwork_key};
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeConnector, FakeLibrary, MemorySettings, fake_media};
use crate::shell::test_support::{manual_runtime, pump};
use crate::shell::{MediaSource, Shell, Startup};
use crate::{MediaSessionPort, MusicLibrary, ServerConnector, SettingsStore, SystemMedia};

const SERVER_A: &str = "server-1";
const SERVER_B: &str = "server-2";
const ALBUM: &str = "album-0";

struct DropSession(Arc<AtomicBool>);

impl MediaSessionPort for DropSession {
    fn publish(&mut self, _now: &NowPlaying) {}

    fn clear(&mut self) {}
}

impl Drop for DropSession {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

fn prepared_runtime(media: SystemMedia) -> (Runtime<Shell>, Arc<ManualExecutor>) {
    let startup = Startup {
        saved_server: None,
        settings: Settings::default(),
        output_device: None,
        updater: None,
        media: Some(MediaSource::Prepared(media)),
    };
    let connector: Arc<dyn ServerConnector> = Arc::new(FakeConnector::default());
    let store: Arc<dyn SettingsStore> = Arc::new(MemorySettings::default());
    manual_runtime(startup, connector, store)
}

#[test]
fn releasing_the_window_drops_the_media_session() {
    let (media, _probe) = fake_media();
    let SystemMedia {
        session: _,
        requests,
        artwork,
    } = media;
    let dropped = Arc::new(AtomicBool::new(false));
    let media = SystemMedia {
        session: Box::new(DropSession(Arc::clone(&dropped))),
        requests,
        artwork,
    };
    let (mut runtime, _executor) = prepared_runtime(media);
    assert!(!dropped.load(Ordering::SeqCst));

    runtime.update(|shell, _| shell.release_window());

    assert!(
        dropped.load(Ordering::SeqCst),
        "the media session is dropped when the window releases"
    );
}

#[test]
fn closing_the_window_releases_the_media_session() {
    let (media, _probe) = fake_media();
    let dropped = Arc::new(AtomicBool::new(false));
    let (mut runtime, _executor) = prepared_runtime(SystemMedia {
        session: Box::new(DropSession(Arc::clone(&dropped))),
        ..media
    });
    assert!(!dropped.load(Ordering::SeqCst));

    assert_eq!(runtime.request_close(), rune::CloseResponse::Close);
    assert!(dropped.load(Ordering::SeqCst));
}

#[test]
fn window_released_hook_drops_native_media_synchronously() {
    let startup = Startup {
        saved_server: None,
        settings: Settings::default(),
        output_device: None,
        updater: None,
        media: None,
    };
    let connector: Arc<dyn ServerConnector> = Arc::new(FakeConnector::default());
    let store: Arc<dyn SettingsStore> = Arc::new(MemorySettings::default());
    let executor: Arc<dyn crate::Executor> = Arc::new(ManualExecutor::new());
    let mut app = crate::shell::app_with_executor(startup, connector, store, executor);
    let Some(mut on_released) = app.on_window_released.take() else {
        unreachable!("the shell registers on_window_released");
    };
    let runtime = app.headless_runtime(crate::shell::INITIAL_SIZE, rune::Env::default());
    let shell = &runtime.state;
    shell
        .native_media
        .0
        .replace(Some(loom_os::MediaSession::disabled()));
    assert!(!shell.native_media.is_empty());

    let dummy = rune::WindowHandle::new("test");
    on_released(&dummy);
    assert!(
        shell.native_media.is_empty(),
        "on_window_released must release native media synchronously"
    );
}

#[test]
fn artwork_for_a_previous_server_is_not_used_for_the_new_one() {
    let (media, probe) = fake_media();
    let (mut runtime, executor) = prepared_runtime(media);
    let library: Arc<dyn MusicLibrary> = Arc::new(FakeLibrary::default());
    let Ok(server_a) = ServerId::try_from(SERVER_A) else {
        unreachable!("the fixture server id is valid");
    };
    let Ok(server_b) = ServerId::try_from(SERVER_B) else {
        unreachable!("the fixture server id is valid");
    };
    let Ok(album) = AlbumId::try_from(ALBUM) else {
        unreachable!("the fixture album id is valid");
    };
    let Ok(mut tracks) = FakeLibrary::tracks(&album) else {
        unreachable!("the fixture album loads its tracks");
    };
    let Some(track) = tracks.first_mut() else {
        unreachable!("the fixture album has a track");
    };
    let Ok(cover) = FakeLibrary::track_cover(&track.id) else {
        unreachable!("the fixture track cover id is valid");
    };
    track.cover_art = Some(cover.clone());
    let update = MediaUpdate {
        track: track.clone(),
        state: PlaybackState::Playing,
        position: Duration::ZERO,
    };
    let background = runtime.state.background.clone();
    executor.hold(MEDIA_ARTWORK_TASK);
    {
        let media = runtime.state.media.as_mut();
        let Some(media) = media else {
            unreachable!("the media bridge is installed");
        };
        media.connect(server_a, Arc::clone(&library));
        media.show(Some(update.clone()), &background);
    }
    {
        let media = runtime.state.media.as_mut();
        let Some(media) = media else {
            unreachable!("the media bridge is installed");
        };
        media.connect(server_b.clone(), Arc::clone(&library));
    }
    executor.release();
    runtime.frame(0.0);
    {
        let media = runtime.state.media.as_mut();
        let Some(media) = media else {
            unreachable!("the media bridge is installed");
        };
        media.show(Some(update), &background);
    }
    pump(&mut runtime, &executor);
    runtime.frame(0.0);

    let expected = probe.artwork.path_for(&artwork_key(&server_b, &cover));
    let published = probe.published.updates().pop().flatten();
    assert_eq!(
        published.and_then(|now| now.artwork),
        Some(expected.clone())
    );
    assert!(expected.is_file());
}
