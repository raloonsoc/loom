use std::{
    sync::{Arc, Mutex, PoisonError, mpsc::Receiver},
    time::Duration,
};

use loom_audio::{
    Command, Engine, EngineOptions, LoadId, NativePhase, NativePlayer, NativeRequest, NativeStatus,
    OutputError, StreamTiming,
};
use loom_domain::{
    AuthenticatedUrl, Bitrate, ChannelCount, Normalization, NormalizationMode, OutputDeviceId,
    PlaybackEvent, PlaybackState, RepeatMode, RouteEndpoint, SpatialAudio, SpatialContainer,
    StreamFormat, StreamHealth, StreamQuality, Surround, SurroundKind, Track, TrackFormat, Volume,
};

use super::{
    LOADING, LONG_CLIP, PAUSED, PLAYING, SEEK_TARGET, STOPPED, TestResult, assert_near,
    fakes::{Clip, FakeOutput, FakeSource, Offsets, Opened, Pace, track},
    lifecycle, queue, started, wait_for, wait_until,
};

const PROGRESS_INTERVAL: Duration = Duration::from_millis(5);
const NATIVE_TIMEOUT: Duration = Duration::from_millis(400);
const HALF_VOLUME: u8 = 50;

#[derive(Debug, Clone, PartialEq)]
enum Call {
    Load(NativeRequest),
    Seek(Duration),
    Playing(bool),
    Amplitude(f32),
    Output(Option<OutputDeviceId>),
    Stop,
}

#[derive(Default)]
struct Script {
    calls: Vec<Call>,
    status: NativeStatus,
}

#[derive(Clone, Default)]
struct Remote(Arc<Mutex<Script>>);

impl Remote {
    fn script(&self) -> std::sync::MutexGuard<'_, Script> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn calls(&self) -> Vec<Call> {
        self.script().calls.clone()
    }

    fn loads(&self) -> Vec<NativeRequest> {
        self.calls()
            .into_iter()
            .filter_map(|call| match call {
                Call::Load(request) => Some(request),
                _ => None,
            })
            .collect()
    }

    fn playing(&self) -> Option<bool> {
        self.calls().into_iter().rev().find_map(|call| match call {
            Call::Playing(playing) => Some(playing),
            _ => None,
        })
    }

    fn report(&self, phase: NativePhase, position: Duration) {
        let mut script = self.script();
        script.status.phase = phase;
        script.status.position = position;
    }

    fn surround(&self, kind: SurroundKind) {
        self.script().status.surround = Some(Surround {
            kind,
            channels: ChannelCount::try_from(6).ok(),
        });
    }

    fn await_loads(&self, count: usize) -> TestResult {
        wait_until(|| self.loads().len() == count)
    }
}

struct FakePlayer(Remote);

impl NativePlayer for FakePlayer {
    fn load(&mut self, request: NativeRequest) {
        let mut script = self.0.script();
        script.status = NativeStatus {
            load: request.load,
            position: request.position,
            ..NativeStatus::default()
        };
        script.calls.push(Call::Load(request));
    }

    fn seek(&mut self, load: LoadId, position: Duration) {
        let mut script = self.0.script();
        script.status.load = load;
        script.status.phase = NativePhase::Opening;
        script.status.position = position;
        script.calls.push(Call::Seek(position));
    }

    fn set_playing(&mut self, playing: bool) {
        self.0.script().calls.push(Call::Playing(playing));
    }

    fn set_amplitude(&mut self, amplitude: f32) {
        self.0.script().calls.push(Call::Amplitude(amplitude));
    }

    fn set_output(&mut self, device: Option<OutputDeviceId>) {
        self.0.script().calls.push(Call::Output(device));
    }

    fn stop(&mut self) {
        self.0.script().calls.push(Call::Stop);
    }

    fn status(&mut self) -> NativeStatus {
        self.0.script().status
    }
}

struct Setup {
    engine: Engine,
    events: Receiver<PlaybackEvent>,
    remote: Remote,
    opens: Receiver<Opened>,
    route: Arc<Mutex<RouteEndpoint>>,
}

fn surround_track(id: &str) -> Result<Track, Box<dyn std::error::Error>> {
    let mut song = track(id)?;
    song.format = TrackFormat {
        suffix: Some("eac3".to_owned()),
        channels: Some(ChannelCount::try_from(6)?),
        ..TrackFormat::default()
    };
    Ok(song)
}

fn setup(
    clips: &[(&Track, Clip)],
    endpoint: RouteEndpoint,
) -> Result<Setup, Box<dyn std::error::Error>> {
    let (output, _device) = FakeOutput::ramp(Pace::Realtime)?;
    let output = output.routed(endpoint);
    let route = output.endpoint();
    let mut output = Some(output);
    let (source, opens) = FakeSource::new(clips, Offsets::Honored);
    let remote = Remote::default();
    let (engine, events) = Engine::spawn_with(
        move |_| output.take().ok_or(OutputError::NoDevice),
        source.with_originals(),
        Arc::default(),
        EngineOptions {
            timing: StreamTiming {
                progress_interval: PROGRESS_INTERVAL,
                native_open_timeout: NATIVE_TIMEOUT,
                ..StreamTiming::default()
            },
            native: Some(Box::new(FakePlayer(remote.clone()))),
        },
    )?;
    Ok(Setup {
        engine,
        events,
        remote,
        opens,
        route,
    })
}

fn headphones(clips: &[(&Track, Clip)]) -> Result<Setup, Box<dyn std::error::Error>> {
    setup(clips, RouteEndpoint::BluetoothHeadphones)
}

fn play_natively(setup: &Setup, songs: &[&Track]) -> TestResult {
    setup.engine.send(Command::Play(queue(songs)?))?;
    setup.remote.await_loads(1)?;
    setup.remote.report(NativePhase::Ready, Duration::ZERO);
    wait_for(&setup.events, &PLAYING)?;
    Ok(())
}

fn original(song: &Track) -> AuthenticatedUrl {
    AuthenticatedUrl::new(format!("http://original/{}", song.id))
}

#[test]
fn a_surround_song_goes_to_the_system_player_with_its_original_file() -> TestResult {
    let song = surround_track("atmos")?;
    let setup = headphones(&[(&song, Clip::Ramp(LONG_CLIP))])?;

    setup.engine.send(Command::Play(queue(&[&song])?))?;
    setup.remote.await_loads(1)?;
    setup.remote.surround(SurroundKind::Atmos);
    setup.remote.report(NativePhase::Ready, Duration::ZERO);
    let seen = wait_for(&setup.events, &PLAYING)?;

    assert_eq!(lifecycle(&seen), [LOADING, started(&song), PLAYING]);
    assert!(seen.iter().any(|event| matches!(
        event,
        PlaybackEvent::StreamFormat { format, .. }
            if format.surround.is_some_and(|surround| surround.kind == SurroundKind::Atmos)
    )));
    let load = setup.remote.loads().remove(0);
    assert_eq!(load.url, original(&song));
    assert_eq!(load.container, SpatialContainer::Eac3);
    wait_until(|| setup.remote.playing() == Some(true))?;
    assert_eq!(setup.opens.try_iter().count(), 0);
    Ok(())
}

#[test]
fn stereo_songs_capped_quality_and_the_setting_off_keep_the_stereo_engine() -> TestResult {
    let stereo = track("stereo")?;
    let surround = surround_track("surround")?;
    let cap = StreamQuality::Capped {
        bitrate: Bitrate::KBPS_128,
        format: StreamFormat::Opus,
    };
    for (song, command) in [
        (&stereo, None),
        (&surround, Some(Command::SetStreamQuality(cap))),
        (&surround, Some(Command::SetSpatialAudio(SpatialAudio::Off))),
    ] {
        let setup = headphones(&[(song, Clip::Ramp(LONG_CLIP))])?;
        if let Some(command) = command {
            setup.engine.send(command)?;
        }

        setup.engine.send(Command::Play(queue(&[song])?))?;
        wait_for(&setup.events, &PLAYING)?;

        assert!(setup.remote.loads().is_empty(), "{}", song.id);
        assert_eq!(setup.opens.try_iter().count(), 1);
    }
    Ok(())
}

#[test]
fn automatic_keeps_stereo_outputs_and_always_does_not() -> TestResult {
    let song = surround_track("surround")?;
    let automatic = setup(&[(&song, Clip::Ramp(LONG_CLIP))], RouteEndpoint::Other)?;
    automatic.engine.send(Command::Play(queue(&[&song])?))?;
    wait_for(&automatic.events, &PLAYING)?;
    assert_eq!(automatic.remote.loads().len(), 0);

    let always = setup(&[(&song, Clip::Ramp(LONG_CLIP))], RouteEndpoint::Other)?;
    always
        .engine
        .send(Command::SetSpatialAudio(SpatialAudio::Always))?;
    play_natively(&always, &[&song])?;
    assert_eq!(always.opens.try_iter().count(), 0);
    Ok(())
}

#[test]
fn pause_resume_and_volume_reach_the_system_player() -> TestResult {
    let song = surround_track("atmos")?;
    let setup = headphones(&[])?;
    play_natively(&setup, &[&song])?;

    setup.engine.send(Command::Pause)?;
    wait_for(&setup.events, &PAUSED)?;
    wait_until(|| setup.remote.playing() == Some(false))?;
    setup.engine.send(Command::Resume)?;
    wait_for(&setup.events, &PLAYING)?;
    wait_until(|| setup.remote.playing() == Some(true))?;
    let volume = Volume::try_from(HALF_VOLUME)?;
    setup.engine.send(Command::SetVolume(volume))?;

    wait_until(|| {
        setup
            .remote
            .calls()
            .contains(&Call::Amplitude(volume.gain()))
    })
}

#[test]
fn a_normalization_boost_never_exceeds_full_scale() -> TestResult {
    let mut song = surround_track("atmos")?;
    song.replay_gain.track_gain = Some(loom_domain::Decibels::try_from(6.0)?);
    let setup = headphones(&[])?;
    setup.engine.send(Command::SetNormalization(Normalization {
        mode: NormalizationMode::Track,
        preamp: loom_domain::Decibels::try_from(6.0)?,
    }))?;

    setup.engine.send(Command::Play(queue(&[&song])?))?;
    setup.remote.await_loads(1)?;

    assert_eq!(setup.remote.loads()[0].amplitude, 1.0);
    Ok(())
}

#[test]
fn progress_follows_the_system_player_and_seeking_stays_on_the_same_load() -> TestResult {
    let song = surround_track("atmos")?;
    let setup = headphones(&[])?;
    play_natively(&setup, &[&song])?;

    setup.remote.report(NativePhase::Ready, SEEK_TARGET);
    wait_for(
        &setup.events,
        &PlaybackEvent::Progress {
            position: SEEK_TARGET,
        },
    )?;
    setup.engine.send(Command::Seek(LONG_CLIP))?;
    wait_for(&setup.events, &LOADING)?;
    wait_until(|| setup.remote.calls().contains(&Call::Seek(LONG_CLIP)))?;
    setup.remote.report(NativePhase::Ready, LONG_CLIP);
    wait_for(&setup.events, &PLAYING)?;

    assert_eq!(setup.remote.loads().len(), 1);
    Ok(())
}

#[test]
fn the_end_of_a_song_advances_the_queue_and_repeat_one_loads_it_again() -> TestResult {
    let first = surround_track("first")?;
    let second = surround_track("second")?;
    let setup = headphones(&[])?;
    play_natively(&setup, &[&first, &second])?;

    setup.remote.report(NativePhase::Ended, LONG_CLIP);
    setup.remote.await_loads(2)?;
    setup.remote.report(NativePhase::Ready, Duration::ZERO);
    wait_for(&setup.events, &started(&second))?;
    setup.engine.send(Command::SetRepeat(RepeatMode::One))?;
    wait_for(&setup.events, &PLAYING)?;
    setup.remote.report(NativePhase::Ended, LONG_CLIP);
    setup.remote.await_loads(3)?;

    assert_eq!(setup.remote.loads()[2].url, original(&second));
    Ok(())
}

#[test]
fn the_last_song_ending_stops_and_silences_the_system_player() -> TestResult {
    let song = surround_track("atmos")?;
    let setup = headphones(&[])?;
    play_natively(&setup, &[&song])?;

    setup.remote.report(NativePhase::Ended, LONG_CLIP);
    let seen = wait_for(&setup.events, &STOPPED)?;

    assert!(seen.contains(&PlaybackEvent::QueueFinished));
    wait_until(|| setup.remote.calls().last() == Some(&Call::Stop))
}

#[test]
fn next_to_a_stereo_song_silences_the_system_player_and_back() -> TestResult {
    let surround = surround_track("atmos")?;
    let stereo = track("stereo")?;
    let setup = headphones(&[(&stereo, Clip::Ramp(LONG_CLIP))])?;
    play_natively(&setup, &[&surround, &stereo])?;

    setup.engine.send(Command::Next)?;
    wait_for(&setup.events, &started(&stereo))?;
    wait_until(|| setup.remote.calls().contains(&Call::Stop))?;
    assert_eq!(setup.opens.try_iter().count(), 1);
    setup.engine.send(Command::Previous)?;

    setup.remote.await_loads(2)
}

#[test]
fn a_cued_song_loads_paused_at_its_position() -> TestResult {
    let song = surround_track("atmos")?;
    let setup = headphones(&[])?;

    setup.engine.send(Command::Cue {
        queue: queue(&[&song])?,
        position: SEEK_TARGET,
    })?;
    setup.remote.await_loads(1)?;
    setup.remote.report(NativePhase::Ready, SEEK_TARGET);
    wait_for(&setup.events, &PAUSED)?;

    assert_eq!(setup.remote.loads()[0].position, SEEK_TARGET);
    assert_ne!(setup.remote.playing(), Some(true));
    Ok(())
}

#[test]
fn a_failure_falls_back_to_the_stereo_engine_once_at_the_same_position() -> TestResult {
    let song = surround_track("atmos")?;
    let setup = headphones(&[(&song, Clip::Ramp(LONG_CLIP))])?;
    play_natively(&setup, &[&song])?;
    setup.remote.report(NativePhase::Ready, SEEK_TARGET);
    wait_for(
        &setup.events,
        &PlaybackEvent::Progress {
            position: SEEK_TARGET,
        },
    )?;

    setup.remote.report(NativePhase::Failed, SEEK_TARGET);
    let seen = wait_for(&setup.events, &PLAYING)?;

    assert!(!seen.iter().any(|event| matches!(
        event,
        PlaybackEvent::TrackStarted(_) | PlaybackEvent::TrackFailed { .. }
    )));
    let opens: Vec<_> = setup.opens.try_iter().collect();
    assert_eq!(opens.len(), 1);
    assert_near(opens[0].position, SEEK_TARGET);
    setup.engine.send(Command::Seek(Duration::ZERO))?;
    wait_for(&setup.events, &PLAYING)?;
    assert_eq!(setup.remote.loads().len(), 1);
    Ok(())
}

#[test]
fn a_song_that_never_opens_falls_back_after_the_timeout() -> TestResult {
    let song = surround_track("atmos")?;
    let setup = headphones(&[(&song, Clip::Ramp(LONG_CLIP))])?;

    setup.engine.send(Command::Play(queue(&[&song])?))?;
    let seen = wait_for(&setup.events, &PLAYING)?;

    assert!(seen.contains(&started(&song)));
    assert_eq!(setup.remote.loads().len(), 1);
    assert_eq!(setup.opens.try_iter().count(), 1);
    Ok(())
}

#[test]
fn waiting_for_data_shows_buffering_without_pausing_the_system_player() -> TestResult {
    let song = surround_track("atmos")?;
    let setup = headphones(&[])?;
    play_natively(&setup, &[&song])?;

    setup.remote.report(NativePhase::Waiting, SEEK_TARGET);
    wait_for(
        &setup.events,
        &PlaybackEvent::StreamHealthChanged(StreamHealth::Buffering),
    )?;
    assert_eq!(setup.remote.playing(), Some(true));
    setup.remote.report(NativePhase::Ready, SEEK_TARGET);

    wait_for(
        &setup.events,
        &PlaybackEvent::StateChanged(PlaybackState::Playing),
    )?;
    Ok(())
}

#[test]
fn turning_the_setting_off_and_on_moves_the_song_between_players_where_it_was() -> TestResult {
    let song = surround_track("atmos")?;
    let setup = headphones(&[(&song, Clip::Ramp(LONG_CLIP))])?;
    play_natively(&setup, &[&song])?;
    setup.remote.report(NativePhase::Ready, SEEK_TARGET);
    wait_for(
        &setup.events,
        &PlaybackEvent::Progress {
            position: SEEK_TARGET,
        },
    )?;

    setup
        .engine
        .send(Command::SetSpatialAudio(SpatialAudio::Off))?;
    wait_for(&setup.events, &PLAYING)?;
    let opens: Vec<_> = setup.opens.try_iter().collect();
    assert_near(opens[0].position, SEEK_TARGET);
    wait_until(|| setup.remote.calls().contains(&Call::Stop))?;
    setup
        .engine
        .send(Command::SetSpatialAudio(SpatialAudio::Automatic))?;
    setup.remote.await_loads(2)?;

    assert!(setup.remote.loads()[1].position >= SEEK_TARGET);
    Ok(())
}

#[test]
fn an_output_that_stops_rendering_surround_moves_the_song_to_the_stereo_engine() -> TestResult {
    let song = surround_track("atmos")?;
    let setup = headphones(&[(&song, Clip::Ramp(LONG_CLIP))])?;
    play_natively(&setup, &[&song])?;
    setup.remote.report(NativePhase::Ready, SEEK_TARGET);

    *setup.route.lock().unwrap_or_else(PoisonError::into_inner) = RouteEndpoint::Other;

    wait_for(&setup.events, &PLAYING)?;
    let opens: Vec<_> = setup.opens.try_iter().collect();
    assert_near(opens[0].position, SEEK_TARGET);
    wait_until(|| setup.remote.calls().contains(&Call::Stop))?;
    Ok(())
}

#[test]
fn surround_without_dolby_is_reported_with_the_channels_of_the_file() -> TestResult {
    let mut song = surround_track("surround")?;
    song.format.suffix = Some("flac".to_owned());
    let setup = headphones(&[])?;

    setup.engine.send(Command::Play(queue(&[&song])?))?;
    setup.remote.await_loads(1)?;
    setup.remote.report(NativePhase::Ready, Duration::ZERO);
    let seen = wait_for(&setup.events, &PLAYING)?;

    let surround = seen.iter().find_map(|event| match event {
        PlaybackEvent::StreamFormat { format, .. } => format.surround,
        _ => None,
    });
    assert_eq!(
        surround,
        Some(Surround {
            kind: SurroundKind::Multichannel,
            channels: ChannelCount::try_from(6).ok(),
        })
    );
    Ok(())
}
