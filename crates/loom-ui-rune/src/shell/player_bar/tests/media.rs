use std::sync::Arc;
use std::time::Duration;

use loom_audio::Command;
use loom_domain::{
    AlbumId, CoverArtId, MediaControlRequest, NowPlaying, PlaybackEvent, PlaybackState,
    SeekDirection, SeekOffset, ServerId, Settings, TrackId, Volume,
};
use loom_os::SEEK_STEP;
use rune::{Env, Key, KeyPlatform, Mods, Runtime};

use super::super::view::PROGRESS_KEY;
use super::{deliver, last_command, player, press, tick};
use crate::MusicLibrary;
use crate::ServerConnector;
use crate::SettingsStore;
use crate::background::Executor;
use crate::background::manual::ManualExecutor;
use crate::fixtures::{
    FakeConnector, FakeLibrary, MediaProbe, MemorySettings, SERVER_ID, fake_media, saved_server,
};
use crate::shell::media_bridge::MEDIA_POLL_INTERVAL;
use crate::shell::test_support::{pump, reset_view_renders, settle, view_renders};
use crate::shell::{INITIAL_SIZE, MediaSource, Shell, Startup, app_with_executor};

const ALBUM: &str = "album-0";
const SECOND_TRACK: &str = "album-0-track-2";
const SECOND_TITLE: &str = "Track 2";
const EARLY_POSITION: Duration = Duration::from_secs(4);
const PREFORWARD_POSITION: Duration = Duration::from_secs(20);
const FORWARD_POSITION: Duration = Duration::from_secs(25);
const SEEK_TARGET: Duration = Duration::from_secs(30);
const PROGRESS_TICKS: [u64; 3] = [1, 2, 3];
const VOLUME_PERCENT: u8 = 40;
const HALFWAY: f32 = 0.5;
const HALF_OF_THE_TRACK: Duration = Duration::from_secs(90);

type Started = (
    Runtime<Shell>,
    Arc<ManualExecutor>,
    Arc<FakeConnector>,
    MediaProbe,
);

fn start_with_media() -> Started {
    let connector = Arc::new(FakeConnector::with_library(FakeLibrary::with_track_covers()));
    let (media, probe) = fake_media();
    let Ok(server) = saved_server() else {
        unreachable!("the fixture server is available");
    };
    let startup = Startup {
        saved_server: Some(server),
        settings: Settings::default(),
        output_device: None,
        updater: None,
        media: Some(MediaSource::Prepared(media)),
    };
    let store: Arc<dyn SettingsStore> = Arc::new(MemorySettings::default());
    let executor = Arc::new(ManualExecutor::new());
    let app = app_with_executor(
        startup,
        Arc::clone(&connector) as Arc<dyn ServerConnector>,
        store,
        Arc::clone(&executor) as Arc<dyn Executor>,
    );
    let mut runtime = app.headless_runtime(INITIAL_SIZE, Env::default());
    runtime.set_key_platform(KeyPlatform::Mac);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let Ok(album) = AlbumId::try_from(ALBUM) else {
        unreachable!("the fixture album id is valid");
    };
    let Ok(detail) = connector.library.album(&album) else {
        unreachable!("the fixture album loads its tracks");
    };
    let Some(first) = detail.tracks.first().map(|track| track.id.clone()) else {
        unreachable!("the fixture album has a track");
    };
    runtime.update(|shell, _| shell.play_tracks(detail.tracks, 0));
    connector.emit(PlaybackEvent::TrackStarted(first));
    connector.emit(PlaybackEvent::StateChanged(PlaybackState::Playing));
    tick(&mut runtime, &executor);
    runtime.frame(0.0);
    (runtime, executor, connector, probe)
}

fn request(
    probe: &MediaProbe,
    runtime: &mut Runtime<Shell>,
    executor: &ManualExecutor,
    request: MediaControlRequest,
) {
    probe.requests.deliver(request);
    executor.advance(MEDIA_POLL_INTERVAL);
    pump(runtime, executor);
    runtime.frame(0.0);
}

fn last_published(probe: &MediaProbe) -> Option<NowPlaying> {
    probe.published.updates().pop().flatten()
}

#[test]
fn a_next_request_from_the_system_advances_the_queue() {
    let (mut runtime, executor, connector, probe) = start_with_media();

    request(&probe, &mut runtime, &executor, MediaControlRequest::Next);

    assert_eq!(last_command(&connector), Some(Command::Next));
}

#[test]
fn a_track_change_publishes_the_new_title_and_artwork_path() {
    let (mut runtime, executor, connector, probe) = start_with_media();
    let Ok(second) = TrackId::try_from(SECOND_TRACK) else {
        unreachable!("the fixture track id is valid");
    };

    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::TrackStarted(second.clone())],
    );

    let expected_artwork = ServerId::try_from(SERVER_ID)
        .ok()
        .zip(FakeLibrary::track_cover(&second).ok())
        .map(|(server, cover): (ServerId, CoverArtId)| probe.artwork.path_for(&server, &cover));
    let published = last_published(&probe);
    assert_eq!(
        published.as_ref().map(|now| now.title.as_str()),
        Some(SECOND_TITLE)
    );
    assert_eq!(
        published.and_then(|now| now.artwork),
        expected_artwork.clone()
    );
    assert!(expected_artwork.is_some_and(|path| path.is_file()));
}

#[test]
fn progress_events_are_not_forwarded_to_the_system() {
    let (mut runtime, executor, connector, probe) = start_with_media();
    let before = probe.published.updates().len();

    for seconds in PROGRESS_TICKS {
        deliver(
            &mut runtime,
            &executor,
            &connector,
            vec![PlaybackEvent::Progress {
                position: Duration::from_secs(seconds),
            }],
        );
    }

    assert_eq!(probe.published.updates().len(), before);
}

#[test]
fn seeking_back_from_the_system_clamps_to_the_start_and_publishes_it() {
    let (mut runtime, executor, connector, probe) = start_with_media();
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::Progress {
            position: EARLY_POSITION,
        }],
    );

    request(
        &probe,
        &mut runtime,
        &executor,
        MediaControlRequest::SeekBy(SeekOffset {
            direction: SeekDirection::Backward,
            amount: SEEK_STEP,
        }),
    );

    assert_eq!(
        last_command(&connector),
        Some(Command::Seek(Duration::ZERO))
    );
    assert_eq!(
        last_published(&probe).map(|now| now.position),
        Some(Duration::ZERO)
    );
}

#[test]
fn a_seek_to_request_publishes_the_new_position() {
    let (mut runtime, executor, connector, probe) = start_with_media();

    request(
        &probe,
        &mut runtime,
        &executor,
        MediaControlRequest::SeekTo(SEEK_TARGET),
    );

    assert_eq!(last_command(&connector), Some(Command::Seek(SEEK_TARGET)));
    assert_eq!(
        last_published(&probe).map(|now| now.position),
        Some(SEEK_TARGET)
    );
}

#[test]
fn a_keyboard_seek_publishes_the_new_position() {
    let (mut runtime, executor, connector, probe) = start_with_media();
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::Progress {
            position: PREFORWARD_POSITION,
        }],
    );

    press(&mut runtime, Key::Right, Mods::SHIFT);

    assert_eq!(
        last_published(&probe).map(|now| now.position),
        Some(FORWARD_POSITION)
    );
}

#[test]
fn dragging_the_progress_slider_publishes_the_new_position() {
    let (mut runtime, _, _, probe) = start_with_media();
    let Some(([x, y, width, height], _)) = runtime.presented(PROGRESS_KEY) else {
        unreachable!("the progress slider is visible");
    };
    let point = (x + width * HALFWAY, y + height / 2.0);
    runtime.pointer_down(point.0, point.1);
    runtime.frame(0.0);
    runtime.pointer_up(point.0, point.1);
    runtime.frame(0.0);

    let expected = player(&runtime).map(|player| player.position);
    assert_eq!(expected, Some(HALF_OF_THE_TRACK));
    assert_eq!(
        last_published(&probe).map(|now| now.position),
        Some(HALF_OF_THE_TRACK)
    );
}

#[test]
fn toggle_requests_pause_and_resume_with_the_engine_state() {
    let (mut runtime, executor, connector, probe) = start_with_media();

    request(&probe, &mut runtime, &executor, MediaControlRequest::Toggle);
    assert_eq!(last_command(&connector), Some(Command::Pause));

    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::StateChanged(PlaybackState::Paused)],
    );
    request(&probe, &mut runtime, &executor, MediaControlRequest::Toggle);
    assert_eq!(last_command(&connector), Some(Command::Resume));
}

#[test]
fn a_volume_request_sets_the_volume() {
    let (mut runtime, executor, connector, probe) = start_with_media();
    let Ok(volume) = Volume::try_from(VOLUME_PERCENT) else {
        unreachable!("the fixture volume is in range");
    };

    request(
        &probe,
        &mut runtime,
        &executor,
        MediaControlRequest::SetVolume(volume),
    );

    assert_eq!(last_command(&connector), Some(Command::SetVolume(volume)));
}

#[test]
fn a_volume_request_rebuilds_the_view() {
    let (mut runtime, executor, _, probe) = start_with_media();
    let Ok(volume) = Volume::try_from(VOLUME_PERCENT) else {
        unreachable!("the fixture volume is in range");
    };

    reset_view_renders();
    request(
        &probe,
        &mut runtime,
        &executor,
        MediaControlRequest::SetVolume(volume),
    );

    assert!(view_renders() > 0, "the volume slider is rebuilt");
}
