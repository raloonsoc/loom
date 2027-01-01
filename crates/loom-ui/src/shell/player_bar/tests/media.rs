use std::sync::Arc;
use std::time::Duration;

use loom_audio::Command;
use loom_domain::{
    AlbumId, Bookmark, CoverArtId, MediaControlRequest, NowPlaying, PlaybackEvent, PlaybackState,
    SeekDirection, SeekOffset, ServerId, Settings, TrackId, Volume,
};
use loom_os::SEEK_STEP;
use rune::{Env, Key, KeyPlatform, Mods, Runtime};

use super::super::view::{PROGRESS_KEY, VOLUME_KEY};
use super::super::volume::MAX_VOLUME_PERCENT;
use super::{deliver, last_command, player, press, tick};
use crate::MusicLibrary;
use crate::ServerConnector;
use crate::SettingsStore;
use crate::background::Executor;
use crate::background::manual::ManualExecutor;
use crate::fixtures::{
    FakeConnector, FakeLibrary, MediaProbe, MemorySettings, SERVER_ID, fake_media, saved_server,
};
use crate::shell::media_bridge::{MEDIA_POLL_INTERVAL, artwork_key};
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
const VOLUME_FILL_KEY: &str = "player-volume/line-fill";
const FILL_TOLERANCE: f32 = 0.5;
const BOOKMARK_POSITION: Duration = Duration::from_secs(60);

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
        .map(|(server, cover): (ServerId, CoverArtId)| {
            probe.artwork.path_for(&artwork_key(&server, &cover))
        });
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
fn a_volume_request_moves_the_live_volume_slider() {
    let (mut runtime, executor, connector, probe) = start_with_media();
    let Ok(volume) = Volume::try_from(VOLUME_PERCENT) else {
        unreachable!("the fixture volume is in range");
    };
    let expected_fraction = f32::from(volume.percent()) / f32::from(MAX_VOLUME_PERCENT);

    reset_view_renders();
    request(
        &probe,
        &mut runtime,
        &executor,
        MediaControlRequest::SetVolume(volume),
    );

    assert_eq!(last_command(&connector), Some(Command::SetVolume(volume)));
    assert_eq!(view_renders(), 0);
    let Some(current) = player(&runtime) else {
        unreachable!("the browser has a player");
    };
    assert_eq!(current.volume_level.get(), f32::from(volume.percent()));
    assert!((current.volume_fraction.get() - expected_fraction).abs() < 0.001);
    let Some(([x, _, width, _], _)) = runtime.presented(VOLUME_KEY) else {
        unreachable!("the volume slider is visible");
    };
    let Some(([fill_x, _, fill_width, _], _)) = runtime.presented(VOLUME_FILL_KEY) else {
        unreachable!("the volume fill is visible");
    };
    let expected = width * expected_fraction;
    assert!(
        (fill_width - expected).abs() <= FILL_TOLERANCE,
        "fill {fill_width} vs {expected}"
    );
    assert!((fill_x - x).abs() <= FILL_TOLERANCE);
}

#[test]
fn media_requests_are_handled_after_idle_polls() {
    let (mut runtime, executor, connector, probe) = start_with_media();
    executor.advance(MEDIA_POLL_INTERVAL);
    executor.advance(MEDIA_POLL_INTERVAL);
    runtime.frame(0.0);

    request(&probe, &mut runtime, &executor, MediaControlRequest::Next);

    assert_eq!(last_command(&connector), Some(Command::Next));
}

#[test]
fn resuming_a_bookmark_publishes_the_new_media_position() {
    let (mut runtime, executor, connector, probe) = start_with_media();
    let Ok(first) = TrackId::try_from(super::FIRST_TRACK) else {
        unreachable!("the fixture track id is valid");
    };
    runtime.update(move |shell, _| {
        let Some(player) = shell
            .browser_mut()
            .and_then(|browser| browser.player.as_mut())
        else {
            unreachable!("the browser has a player");
        };
        player.bookmarks.offer = Some(Bookmark {
            track: first,
            position: BOOKMARK_POSITION,
        });
    });
    runtime.update(|shell, _| shell.resume_from_bookmark());
    pump(&mut runtime, &executor);
    runtime.frame(0.0);

    assert_eq!(
        last_command(&connector),
        Some(Command::Seek(BOOKMARK_POSITION))
    );
    assert_eq!(
        last_published(&probe).map(|now| now.position),
        Some(BOOKMARK_POSITION)
    );
}
