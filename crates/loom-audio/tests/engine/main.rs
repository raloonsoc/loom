mod fakes;
mod fallback;
mod native;
mod next_track;
mod output_switch;
mod queue_insert;
mod queue_move;
mod rest;
mod stream_health;

use std::{
    error::Error,
    sync::{
        Arc,
        mpsc::{Receiver, RecvTimeoutError},
    },
    thread,
    time::{Duration, Instant},
};

use fakes::{
    Clip, FakeDevice, FakeOutput, FakeSource, Offsets, Pace, level_sample, ramp_sample_at, track,
};
use loom_audio::{
    AudioOutput, Codecs, Command, DeviceOutput, Engine, EngineError, EngineOptions, OutputError,
    StreamTiming, TrackSource,
};
use loom_domain::{
    Advance, AudioCodec, BitDepth, Bitrate, Decibels, DecodedFormat, Hertz, Normalization,
    NormalizationMode, Peak, PlaybackEvent, PlaybackQueue, PlaybackState, RepeatMode, ReplayGain,
    ShuffleSeed, StreamFormat, StreamQuality, Track, TrackFailure, TrackId, Volume,
};

type TestResult = Result<(), Box<dyn Error>>;

const EVENT_TIMEOUT: Duration = Duration::from_secs(10);
const SETTLE: Duration = Duration::from_millis(100);
const POLL_INTERVAL: Duration = Duration::from_millis(5);
const LONG_CLIP: Duration = Duration::from_secs(20);
const SHORT_CLIP: Duration = Duration::from_millis(500);
const SEEK_TARGET: Duration = Duration::from_secs(3);
const POSITION_TOLERANCE: Duration = Duration::from_millis(10);
const SAMPLE_TOLERANCE: f32 = 1.0e-4;
const FIXTURE_SAMPLES: usize = 2 * 44_100 * 2;
const FIXTURE_SAMPLE_RATE: u32 = 44_100;
const FIXTURE_BIT_DEPTH: u8 = 16;
const SHUFFLE_SEED: ShuffleSeed = ShuffleSeed(7);
const SHUFFLED_TRACKS: usize = 6;
const HALF_VOLUME_PERCENT: u8 = 50;
const NINETY_PERCENT_LEVEL: i16 = 29_491;
const HALF_LEVEL: i16 = 16_384;
const BOOST_DECIBELS: f32 = 6.0;
const CUT_DECIBELS: f32 = -6.0;
const LEVEL_TOLERANCE: f32 = 1.0e-3;
const FULL_SCALE: f32 = 1.0;

const LOADING: PlaybackEvent = PlaybackEvent::StateChanged(PlaybackState::Loading);
const PLAYING: PlaybackEvent = PlaybackEvent::StateChanged(PlaybackState::Playing);
const PAUSED: PlaybackEvent = PlaybackEvent::StateChanged(PlaybackState::Paused);
const STOPPED: PlaybackEvent = PlaybackEvent::StateChanged(PlaybackState::Stopped);

fn spawn<O, S>(output: O, source: S) -> Result<(Engine, Receiver<PlaybackEvent>), EngineError>
where
    O: AudioOutput + Send + 'static,
    S: TrackSource + 'static,
{
    let mut output = Some(output);
    Engine::spawn_with(
        move |_| output.take().ok_or(OutputError::NoDevice),
        source,
        Arc::new(Codecs::default()),
        patient_options(),
    )
}

fn patient_options() -> EngineOptions {
    EngineOptions {
        timing: StreamTiming {
            buffering_delay: EVENT_TIMEOUT,
            loading_buffering_delay: EVENT_TIMEOUT,
            ..StreamTiming::default()
        },
        ..EngineOptions::default()
    }
}

fn queue(tracks: &[&Track]) -> Result<PlaybackQueue, Box<dyn Error>> {
    Ok(PlaybackQueue::new(
        tracks.iter().map(|&track| track.clone()).collect(),
        0,
    )?)
}

fn wait_for(
    events: &Receiver<PlaybackEvent>,
    wanted: &PlaybackEvent,
) -> Result<Vec<PlaybackEvent>, Box<dyn Error>> {
    let deadline = Instant::now() + EVENT_TIMEOUT;
    let mut seen = Vec::new();
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        let event = events
            .recv_timeout(remaining)
            .map_err(|error| format!("waiting for {wanted:?}: {error}, saw {seen:?}"))?;
        let found = event == *wanted;
        seen.push(event);
        if found {
            return Ok(seen);
        }
    }
}

fn wait_until(condition: impl Fn() -> bool) -> TestResult {
    let deadline = Instant::now() + EVENT_TIMEOUT;
    while !condition() {
        if Instant::now() > deadline {
            return Err("condition not reached in time".into());
        }
        thread::sleep(POLL_INTERVAL);
    }
    Ok(())
}

fn lifecycle(events: &[PlaybackEvent]) -> Vec<PlaybackEvent> {
    events
        .iter()
        .filter(|event| {
            !matches!(
                event,
                PlaybackEvent::Progress { .. }
                    | PlaybackEvent::QueueChanged { .. }
                    | PlaybackEvent::StreamFormat { .. }
            )
        })
        .cloned()
        .collect()
}

fn progress_after_loading(events: &[PlaybackEvent]) -> Option<Duration> {
    let mut after_loading = events.iter().skip_while(|&event| *event != LOADING);
    after_loading.find_map(|event| match event {
        PlaybackEvent::Progress { position } => Some(*position),
        _ => None,
    })
}

fn assert_near(actual: Duration, expected: Duration) {
    assert!(
        actual.abs_diff(expected) <= POSITION_TOLERANCE,
        "position {actual:?}, expected {expected:?}"
    );
}

fn started(track: &Track) -> PlaybackEvent {
    PlaybackEvent::TrackStarted(track.id.clone())
}

fn failed(track: &Track, reason: TrackFailure) -> PlaybackEvent {
    PlaybackEvent::TrackFailed {
        track: track.id.clone(),
        reason,
    }
}

fn ids(tracks: &[&Track]) -> Vec<TrackId> {
    tracks.iter().map(|track| track.id.clone()).collect()
}

fn queue_changed(current: &Track, played: &[&Track], upcoming: &[&Track]) -> PlaybackEvent {
    PlaybackEvent::QueueChanged {
        current: Some(current.id.clone()),
        played: ids(played),
        upcoming: ids(upcoming),
    }
}

fn assert_output_idle(device: &FakeDevice) {
    thread::sleep(SETTLE);
    let consumed = device.consumed_samples();
    thread::sleep(SETTLE);
    assert_eq!(device.consumed_samples(), consumed);
}

#[test]
fn end_of_stream_starts_the_next_queued_track_and_emits_a_track_started_event() -> TestResult {
    let (first, second) = (track("first")?, track("second")?);
    let (output, device) = FakeOutput::fixture(Pace::Fast)?;
    let (source, _) = FakeSource::new(
        &[(&first, Clip::Fixture), (&second, Clip::Fixture)],
        Offsets::Ignored,
    );
    let (engine, events) = spawn(output, source)?;

    engine.send(Command::Play(queue(&[&first, &second])?))?;

    let seen = wait_for(&events, &STOPPED)?;
    let milestones: Vec<_> = lifecycle(&seen)
        .into_iter()
        .filter(|event| *event != LOADING && *event != PLAYING)
        .collect();
    assert_eq!(
        milestones,
        [
            started(&first),
            started(&second),
            PlaybackEvent::QueueFinished,
            STOPPED,
        ]
    );
    assert_eq!(device.consumed_samples(), 2 * FIXTURE_SAMPLES);
    Ok(())
}

#[test]
fn seeking_while_paused_stays_paused() -> TestResult {
    let song = track("song")?;
    let (output, device) = FakeOutput::ramp(Pace::Realtime)?;
    let (source, _) = FakeSource::new(&[(&song, Clip::Ramp(LONG_CLIP))], Offsets::Ignored);
    let (engine, events) = spawn(output, source)?;
    engine.send(Command::Play(queue(&[&song])?))?;
    wait_for(&events, &PLAYING)?;
    engine.send(Command::Pause)?;
    wait_for(&events, &PAUSED)?;

    engine.send(Command::Seek(SEEK_TARGET))?;

    let seen = wait_for(&events, &PAUSED)?;
    assert_eq!(lifecycle(&seen), [LOADING, PAUSED]);
    assert_near(
        progress_after_loading(&seen).ok_or("no progress after seeking")?,
        SEEK_TARGET,
    );
    assert_output_idle(&device);
    assert!(events.try_iter().all(|event| event != PLAYING));
    Ok(())
}

#[test]
fn cueing_a_queue_loads_its_track_paused_at_the_position_until_resumed() -> TestResult {
    let tracks = [track("one")?, track("two")?];
    let (output, device) = FakeOutput::ramp(Pace::Realtime)?;
    let clips: Vec<(&Track, Clip)> = tracks
        .iter()
        .map(|track| (track, Clip::Ramp(LONG_CLIP)))
        .collect();
    let (source, _) = FakeSource::new(&clips, Offsets::Ignored);
    let (engine, events) = spawn(output, source)?;
    let [one, two] = &tracks;

    engine.send(Command::Cue {
        queue: PlaybackQueue::new(vec![one.clone(), two.clone()], 1)?,
        position: SEEK_TARGET,
    })?;

    let seen = wait_for(&events, &PAUSED)?;
    assert_eq!(lifecycle(&seen), [LOADING, started(two), PAUSED]);
    assert_near(
        progress_after_loading(&seen).ok_or("no progress after cueing")?,
        SEEK_TARGET,
    );
    assert_output_idle(&device);
    engine.send(Command::Resume)?;
    wait_for(&events, &PLAYING)?;
    wait_until(|| device.consumed_samples() > 0)
}

#[test]
fn pausing_stops_the_output_and_resuming_continues_playback() -> TestResult {
    let song = track("song")?;
    let (output, device) = FakeOutput::ramp(Pace::Realtime)?;
    let (source, _) = FakeSource::new(&[(&song, Clip::Ramp(LONG_CLIP))], Offsets::Ignored);
    let (engine, events) = spawn(output, source)?;
    engine.send(Command::Play(queue(&[&song])?))?;
    wait_for(&events, &PLAYING)?;

    engine.send(Command::Pause)?;
    wait_for(&events, &PAUSED)?;
    assert_output_idle(&device);

    let paused_at = device.consumed_samples();
    engine.send(Command::Resume)?;
    wait_for(&events, &PLAYING)?;
    wait_until(|| device.consumed_samples() > paused_at)
}

#[test]
fn next_and_previous_move_through_the_queue() -> TestResult {
    let tracks = [track("one")?, track("two")?, track("three")?];
    let (output, _device) = FakeOutput::ramp(Pace::Realtime)?;
    let clips: Vec<(&Track, Clip)> = tracks
        .iter()
        .map(|track| (track, Clip::Ramp(LONG_CLIP)))
        .collect();
    let (source, _) = FakeSource::new(&clips, Offsets::Ignored);
    let (engine, events) = spawn(output, source)?;
    let [one, two, three] = &tracks;
    engine.send(Command::Play(queue(&[one, two, three])?))?;
    wait_for(&events, &started(one))?;

    engine.send(Command::Next)?;
    wait_for(&events, &started(two))?;
    engine.send(Command::Next)?;
    wait_for(&events, &started(three))?;
    engine.send(Command::Previous)?;

    let seen = wait_for(&events, &started(two))?;
    assert_eq!(lifecycle(&seen), [PLAYING, LOADING, started(two)]);
    Ok(())
}

#[test]
fn playing_and_skipping_publish_the_upcoming_tracks() -> TestResult {
    let tracks = [track("one")?, track("two")?, track("three")?];
    let (output, _device) = FakeOutput::ramp(Pace::Realtime)?;
    let clips: Vec<(&Track, Clip)> = tracks
        .iter()
        .map(|track| (track, Clip::Ramp(LONG_CLIP)))
        .collect();
    let (source, _) = FakeSource::new(&clips, Offsets::Ignored);
    let (engine, events) = spawn(output, source)?;
    let [one, two, three] = &tracks;

    engine.send(Command::Play(queue(&[one, two, three])?))?;
    wait_for(&events, &queue_changed(one, &[], &[two, three]))?;
    engine.send(Command::Next)?;

    wait_for(&events, &queue_changed(two, &[one], &[three]))?;
    Ok(())
}

#[test]
fn jumping_to_a_track_starts_it_and_publishes_what_follows() -> TestResult {
    let tracks = [track("one")?, track("two")?, track("three")?];
    let (output, _device) = FakeOutput::ramp(Pace::Realtime)?;
    let clips: Vec<(&Track, Clip)> = tracks
        .iter()
        .map(|track| (track, Clip::Ramp(LONG_CLIP)))
        .collect();
    let (source, _) = FakeSource::new(&clips, Offsets::Ignored);
    let (engine, events) = spawn(output, source)?;
    let [one, two, three] = &tracks;
    engine.send(Command::Play(queue(&[one, two, three])?))?;
    wait_for(&events, &started(one))?;

    engine.send(Command::JumpTo(two.id.clone()))?;

    let seen = wait_for(&events, &started(two))?;
    assert!(
        seen.contains(&queue_changed(two, &[one], &[three])),
        "saw {seen:?}"
    );
    Ok(())
}

#[test]
fn next_on_the_last_track_finishes_the_queue() -> TestResult {
    let song = track("song")?;
    let (output, device) = FakeOutput::ramp(Pace::Realtime)?;
    let (source, _) = FakeSource::new(&[(&song, Clip::Ramp(LONG_CLIP))], Offsets::Ignored);
    let (engine, events) = spawn(output, source)?;
    engine.send(Command::Play(queue(&[&song])?))?;
    wait_for(&events, &PLAYING)?;

    engine.send(Command::Next)?;

    let seen = wait_for(&events, &STOPPED)?;
    assert_eq!(lifecycle(&seen), [PlaybackEvent::QueueFinished, STOPPED]);
    assert_output_idle(&device);
    Ok(())
}

#[test]
fn stopping_halts_the_output() -> TestResult {
    let song = track("song")?;
    let (output, device) = FakeOutput::ramp(Pace::Realtime)?;
    let (source, _) = FakeSource::new(&[(&song, Clip::Ramp(LONG_CLIP))], Offsets::Ignored);
    let (engine, events) = spawn(output, source)?;
    engine.send(Command::Play(queue(&[&song])?))?;
    wait_for(&events, &PLAYING)?;

    engine.send(Command::Stop)?;

    let seen = wait_for(&events, &STOPPED)?;
    assert_eq!(lifecycle(&seen), [STOPPED]);
    assert_output_idle(&device);
    Ok(())
}

fn seek_while_playing(offsets: Offsets) -> TestResult {
    let song = track("song")?;
    let (output, device) = FakeOutput::ramp(Pace::Realtime)?;
    let (source, opens) = FakeSource::new(&[(&song, Clip::Ramp(LONG_CLIP))], offsets);
    let (engine, events) = spawn(output, source)?;
    engine.send(Command::Play(queue(&[&song])?))?;
    wait_for(&events, &PLAYING)?;
    let first = device.first_samples.recv_timeout(EVENT_TIMEOUT)?;
    assert!(first.abs() <= SAMPLE_TOLERANCE);

    engine.send(Command::Seek(SEEK_TARGET))?;

    let seen = wait_for(&events, &PLAYING)?;
    assert_eq!(lifecycle(&seen), [LOADING, PLAYING]);
    assert_near(
        progress_after_loading(&seen).ok_or("no progress after seeking")?,
        SEEK_TARGET,
    );
    let resumed = device.first_samples.recv_timeout(EVENT_TIMEOUT)?;
    assert!(
        (resumed - ramp_sample_at(SEEK_TARGET)).abs() <= SAMPLE_TOLERANCE,
        "first sample after seeking was {resumed}"
    );
    assert_eq!(
        opens
            .try_iter()
            .map(|opened| opened.position)
            .collect::<Vec<_>>(),
        [Duration::ZERO, SEEK_TARGET]
    );
    Ok(())
}

#[test]
fn seeking_a_source_without_offsets_discards_audio_up_to_the_position() -> TestResult {
    seek_while_playing(Offsets::Ignored)
}

#[test]
fn seeking_a_source_with_offsets_starts_the_stream_at_the_position() -> TestResult {
    seek_while_playing(Offsets::Honored)
}

#[test]
fn reports_the_format_it_decodes_for_the_track() -> TestResult {
    let song = track("song")?;
    let (output, _device) = FakeOutput::fixture(Pace::Fast)?;
    let (source, _) = FakeSource::new(&[(&song, Clip::Fixture)], Offsets::Ignored);
    let (engine, events) = spawn(output, source)?;

    engine.send(Command::Play(queue(&[&song])?))?;

    wait_for(
        &events,
        &PlaybackEvent::StreamFormat {
            track: song.id.clone(),
            format: DecodedFormat {
                codec: Some(AudioCodec::Flac),
                sample_rate: Some(Hertz::try_from(FIXTURE_SAMPLE_RATE)?),
                bit_depth: Some(BitDepth::try_from(FIXTURE_BIT_DEPTH)?),
                surround: None,
            },
        },
    )?;
    Ok(())
}

#[test]
fn every_stream_opened_after_a_quality_change_uses_the_new_quality() -> TestResult {
    let song = track("song")?;
    let (output, _device) = FakeOutput::ramp(Pace::Realtime)?;
    let (source, opens) = FakeSource::new(&[(&song, Clip::Ramp(LONG_CLIP))], Offsets::Honored);
    let (engine, events) = spawn(output, source)?;
    let capped = StreamQuality::Capped {
        bitrate: Bitrate::KBPS_128,
        format: StreamFormat::Mp3,
    };

    engine.send(Command::Play(queue(&[&song])?))?;
    wait_for(&events, &PLAYING)?;
    engine.send(Command::SetStreamQuality(capped))?;
    engine.send(Command::Seek(SEEK_TARGET))?;
    wait_for(&events, &PLAYING)?;

    assert_eq!(
        opens
            .try_iter()
            .map(|opened| opened.quality)
            .collect::<Vec<_>>(),
        [StreamQuality::Original, capped]
    );
    Ok(())
}

fn normalized_track(gain: f32, peak: i16) -> Result<Track, Box<dyn Error>> {
    Ok(Track {
        replay_gain: ReplayGain {
            track_gain: Some(Decibels::try_from(gain)?),
            track_peak: Some(Peak::try_from(level_sample(peak))?),
            ..ReplayGain::default()
        },
        ..track("song")?
    })
}

fn normalize(mode: NormalizationMode) -> Command {
    Command::SetNormalization(Normalization {
        mode,
        preamp: Decibels::ZERO,
    })
}

fn level_settles_at(device: &FakeDevice, expected: f32) -> TestResult {
    wait_until(|| (device.latest_sample() - expected).abs() <= LEVEL_TOLERANCE).map_err(|_| {
        format!(
            "level stayed at {}, expected {expected}",
            device.latest_sample()
        )
        .into()
    })
}

#[test]
fn a_boosting_gain_never_pushes_a_sample_past_full_scale() -> TestResult {
    let song = normalized_track(BOOST_DECIBELS, NINETY_PERCENT_LEVEL)?;
    let (output, device) = FakeOutput::ramp(Pace::Fast)?;
    let (source, _) = FakeSource::new(
        &[(&song, Clip::Level(NINETY_PERCENT_LEVEL))],
        Offsets::Honored,
    );
    let (engine, events) = spawn(output, source)?;

    engine.send(normalize(NormalizationMode::Track))?;
    engine.send(Command::Play(queue(&[&song])?))?;
    wait_for(&events, &PLAYING)?;
    level_settles_at(&device, FULL_SCALE)?;

    assert!(
        device.loudest_sample() <= FULL_SCALE,
        "a sample reached {}",
        device.loudest_sample()
    );
    Ok(())
}

#[test]
fn switching_the_normalization_mode_changes_the_level_without_restarting() -> TestResult {
    let song = normalized_track(CUT_DECIBELS, HALF_LEVEL)?;
    let (output, device) = FakeOutput::ramp(Pace::Realtime)?;
    let (source, opens) = FakeSource::new(&[(&song, Clip::Level(HALF_LEVEL))], Offsets::Honored);
    let (engine, events) = spawn(output, source)?;
    let original = level_sample(HALF_LEVEL);

    engine.send(normalize(NormalizationMode::Track))?;
    engine.send(Command::Play(queue(&[&song])?))?;
    wait_for(&events, &PLAYING)?;
    level_settles_at(
        &device,
        original * Decibels::try_from(CUT_DECIBELS)?.amplitude(),
    )?;

    engine.send(normalize(NormalizationMode::Off))?;

    level_settles_at(&device, original)?;
    assert_eq!(opens.try_iter().count(), 1, "the track was not reopened");
    Ok(())
}

#[test]
fn the_volume_applies_to_every_track_opened_after_it_was_set() -> TestResult {
    let song = track("song")?;
    let (output, device) = FakeOutput::ramp(Pace::Realtime)?;
    let (source, _opens) = FakeSource::new(&[(&song, Clip::Ramp(LONG_CLIP))], Offsets::Honored);
    let (engine, events) = spawn(output, source)?;
    let half = Volume::try_from(HALF_VOLUME_PERCENT)?;

    engine.send(Command::SetVolume(half))?;
    engine.send(Command::Play(queue(&[&song])?))?;
    wait_for(&events, &PLAYING)?;
    device.first_samples.recv_timeout(EVENT_TIMEOUT)?;
    engine.send(Command::Seek(SEEK_TARGET))?;
    wait_for(&events, &PLAYING)?;

    let resumed = device.first_samples.recv_timeout(EVENT_TIMEOUT)?;
    let expected = ramp_sample_at(SEEK_TARGET) * half.gain();
    assert!(
        (resumed - expected).abs() <= SAMPLE_TOLERANCE,
        "first sample at half volume was {resumed}, expected {expected}"
    );
    Ok(())
}

#[test]
fn failing_tracks_are_reported_and_playback_moves_on() -> TestResult {
    let (missing, broken, fine) = (track("missing")?, track("broken")?, track("fine")?);
    let (output, _device) = FakeOutput::ramp(Pace::Fast)?;
    let (source, _) = FakeSource::new(
        &[
            (&missing, Clip::Missing),
            (&broken, Clip::Garbage),
            (&fine, Clip::Ramp(SHORT_CLIP)),
        ],
        Offsets::Ignored,
    );
    let (engine, events) = spawn(output, source)?;

    engine.send(Command::Play(queue(&[&missing, &broken, &fine])?))?;

    let seen = wait_for(&events, &STOPPED)?;
    assert_eq!(
        lifecycle(&seen),
        [
            LOADING,
            failed(&missing, TrackFailure::Unavailable),
            failed(&broken, TrackFailure::Undecodable),
            started(&fine),
            PLAYING,
            PlaybackEvent::QueueFinished,
            STOPPED,
        ]
    );
    Ok(())
}

#[test]
fn playback_stops_after_three_consecutive_failures() -> TestResult {
    let tracks = [track("a")?, track("b")?, track("c")?, track("d")?];
    let (output, _device) = FakeOutput::ramp(Pace::Fast)?;
    let clips: Vec<(&Track, Clip)> = tracks.iter().map(|track| (track, Clip::Missing)).collect();
    let (source, _) = FakeSource::new(&clips, Offsets::Ignored);
    let (engine, events) = spawn(output, source)?;
    let [a, b, c, d] = &tracks;

    engine.send(Command::Play(queue(&[a, b, c, d])?))?;

    let seen = wait_for(&events, &STOPPED)?;
    assert_eq!(
        lifecycle(&seen),
        [
            LOADING,
            failed(a, TrackFailure::Unavailable),
            failed(b, TrackFailure::Unavailable),
            failed(c, TrackFailure::Unavailable),
            STOPPED,
        ]
    );
    thread::sleep(SETTLE);
    assert_eq!(events.try_iter().count(), 0);
    Ok(())
}

#[test]
fn repeat_one_replays_the_track_at_end_of_stream() -> TestResult {
    let (song, other) = (track("song")?, track("other")?);
    let (output, _device) = FakeOutput::ramp(Pace::Fast)?;
    let (source, _) = FakeSource::new(
        &[
            (&song, Clip::Ramp(SHORT_CLIP)),
            (&other, Clip::Ramp(SHORT_CLIP)),
        ],
        Offsets::Ignored,
    );
    let (engine, events) = spawn(output, source)?;

    engine.send(Command::Play(queue(&[&song, &other])?))?;
    engine.send(Command::SetRepeat(RepeatMode::One))?;

    wait_for(&events, &started(&song))?;
    let seen = wait_for(&events, &started(&song))?;
    assert!(!seen.contains(&started(&other)));
    Ok(())
}

#[test]
fn enabling_shuffle_skips_to_the_shuffled_next_track() -> TestResult {
    let tracks = (0..SHUFFLED_TRACKS)
        .map(|index| track(&format!("track-{index}")))
        .collect::<Result<Vec<_>, _>>()?;
    let (output, _device) = FakeOutput::ramp(Pace::Realtime)?;
    let clips: Vec<(&Track, Clip)> = tracks
        .iter()
        .map(|track| (track, Clip::Ramp(LONG_CLIP)))
        .collect();
    let (source, _) = FakeSource::new(&clips, Offsets::Ignored);
    let (engine, events) = spawn(output, source)?;
    let mut expected = PlaybackQueue::new(tracks.clone(), 0)?;
    expected.enable_shuffle(SHUFFLE_SEED);
    let next = expected
        .advance(Advance::Skip)
        .ok_or("shuffled queue has no next track")?;
    engine.send(Command::Play(PlaybackQueue::new(tracks.clone(), 0)?))?;
    wait_for(&events, &PLAYING)?;

    engine.send(Command::EnableShuffle(SHUFFLE_SEED))?;
    engine.send(Command::Next)?;

    let seen = wait_for(&events, &PLAYING)?;
    assert_eq!(lifecycle(&seen), [LOADING, started(next), PLAYING]);
    Ok(())
}

#[test]
fn enabling_shuffle_publishes_the_shuffled_upcoming_tracks() -> TestResult {
    let tracks = (0..SHUFFLED_TRACKS)
        .map(|index| track(&format!("track-{index}")))
        .collect::<Result<Vec<_>, _>>()?;
    let (output, _device) = FakeOutput::ramp(Pace::Realtime)?;
    let clips: Vec<(&Track, Clip)> = tracks
        .iter()
        .map(|track| (track, Clip::Ramp(LONG_CLIP)))
        .collect();
    let (source, _) = FakeSource::new(&clips, Offsets::Ignored);
    let (engine, events) = spawn(output, source)?;
    let mut expected = PlaybackQueue::new(tracks.clone(), 0)?;
    expected.enable_shuffle(SHUFFLE_SEED);
    let shuffled: Vec<&Track> = expected.upcoming().collect();
    engine.send(Command::Play(PlaybackQueue::new(tracks.clone(), 0)?))?;
    wait_for(&events, &PLAYING)?;

    engine.send(Command::EnableShuffle(SHUFFLE_SEED))?;

    wait_for(&events, &queue_changed(&tracks[0], &[], &shuffled))?;
    Ok(())
}

#[test]
fn dropping_the_engine_stops_its_thread() -> TestResult {
    let song = track("song")?;
    let (output, _device) = FakeOutput::ramp(Pace::Realtime)?;
    let (source, _) = FakeSource::new(&[(&song, Clip::Ramp(LONG_CLIP))], Offsets::Ignored);
    let (engine, events) = spawn(output, source)?;
    engine.send(Command::Play(queue(&[&song])?))?;
    wait_for(&events, &PLAYING)?;

    drop(engine);

    let outcome = loop {
        match events.recv_timeout(EVENT_TIMEOUT) {
            Ok(_) => {}
            Err(error) => break error,
        }
    };
    assert_eq!(outcome, RecvTimeoutError::Disconnected);
    Ok(())
}

#[test]
fn spawning_reports_an_output_that_cannot_open() {
    let (source, _) = FakeSource::new(&[], Offsets::Ignored);

    let outcome = Engine::spawn(
        |_| Err::<DeviceOutput, _>(OutputError::NoDevice),
        source,
        Arc::new(Codecs::default()),
    );

    assert!(matches!(
        outcome,
        Err(EngineError::Output(OutputError::NoDevice))
    ));
}

#[test]
#[ignore = "plays the fixture through the default audio device"]
fn plays_the_fixture_through_the_default_audio_device() -> TestResult {
    let song = track("song")?;
    let (source, _) = FakeSource::new(&[(&song, Clip::Fixture)], Offsets::Ignored);
    let (engine, events) = Engine::spawn(DeviceOutput::open, source, Arc::new(Codecs::default()))?;

    engine.send(Command::Play(queue(&[&song])?))?;

    let seen = wait_for(&events, &STOPPED)?;
    assert_eq!(
        lifecycle(&seen),
        [
            LOADING,
            started(&song),
            PLAYING,
            PlaybackEvent::QueueFinished,
            STOPPED,
        ]
    );
    Ok(())
}
