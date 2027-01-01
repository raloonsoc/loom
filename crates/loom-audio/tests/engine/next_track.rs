use std::{
    error::Error,
    f32::consts::{FRAC_1_SQRT_2, TAU},
    sync::{
        Mutex, PoisonError,
        mpsc::{self, Receiver, TryRecvError},
    },
    thread,
    time::Duration,
};

use loom_audio::{Command, Engine, OpenedTrack, Rendition, StreamError, TrackSource};
use loom_domain::{
    Crossfade, PlaybackEvent, QueuePlacement, RepeatMode, StreamQuality, Track, TrackId,
    TrackOrigin, Volume,
};

use crate::{
    EVENT_TIMEOUT, LOADING, PAUSED, PLAYING, SETTLE, TestResult,
    fakes::{
        Clip, FakeDevice, FakeOutput, FakeSource, Half, LEVEL_CLIP, Offsets, Opened, Pace,
        RAMP_SAMPLE_RATE, level_sample, track,
    },
    queue, spawn, wait_for, wait_until,
};

const OLD: i16 = 16_384;
const NEW: i16 = 8_192;
const NEWEST: i16 = 4_096;
const SIX_SECONDS: u8 = 6;
const TWELVE_SECONDS: u8 = 12;
const TOLERANCE: f32 = 1.0e-3;
const TONE_FREQUENCY: f32 = 441.0;
const TONE_RATE: u16 = 44_100;
const TONE_LEVEL: f32 = 0.5;
const INAUDIBLE: f32 = 2.0e-3;
const STEREO: usize = 2;
const ALMOST_THE_END: Duration = Duration::from_secs(18);
const NEAR_THE_END: Duration = Duration::from_secs(12);

struct Listening {
    engine: Engine,
    events: Receiver<PlaybackEvent>,
    device: FakeDevice,
    opened: Receiver<Opened>,
}

struct LateSource {
    songs: FakeSource,
    late: TrackId,
    arrives: Mutex<Receiver<()>>,
}

impl TrackSource for LateSource {
    fn open(
        &self,
        track: &Track,
        position: Duration,
        quality: StreamQuality,
        rendition: Rendition,
    ) -> Result<OpenedTrack, StreamError> {
        if track.id == self.late {
            self.arrives
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .recv_timeout(EVENT_TIMEOUT)
                .map_err(|_| StreamError::Timeout)?;
        }
        self.songs.open(track, position, quality, rendition)
    }
}

fn song(id: &str) -> Result<Track, Box<dyn Error>> {
    let mut track = track(id)?;
    track.duration = Some(LEVEL_CLIP);
    Ok(track)
}

fn listen(clips: &[(&Track, Clip)], crossfade: u8) -> Result<Listening, Box<dyn Error>> {
    let (source, opened) = FakeSource::new(clips, Offsets::Honored);
    let (output, device) = FakeOutput::ramp(Pace::Fast)?;
    let (engine, events) = spawn(output, source)?;
    engine.send(Command::SetCrossfade(Crossfade::try_from(crossfade)?))?;
    Ok(Listening {
        engine,
        events,
        device,
        opened,
    })
}

fn started(track: &TrackId) -> PlaybackEvent {
    PlaybackEvent::TrackStarted(track.clone())
}

fn samples_in(duration: Duration) -> usize {
    usize::try_from(duration.as_millis() * u128::from(RAMP_SAMPLE_RATE) / 1_000)
        .unwrap_or(usize::MAX)
}

fn close(heard: f32, expected: f32) -> bool {
    (heard - expected).abs() < TOLERANCE
}

fn opened_count(opened: &Receiver<Opened>) -> usize {
    opened.try_iter().count()
}

#[test]
fn plays_two_halves_of_one_sound_without_a_silence_or_a_click() -> TestResult {
    let (first, second) = (track("first")?, track("second")?);
    let clips = [
        (&first, Clip::Half(Half::First)),
        (&second, Clip::Half(Half::Second)),
    ];
    let (source, _opened) = FakeSource::new(&clips, Offsets::Ignored);
    let (output, device) = FakeOutput::fixture(Pace::Realtime)?;
    let (engine, events) = spawn(output, source)?;

    engine.send(Command::Play(queue(&[&first, &second])?))?;
    wait_for(&events, &PlaybackEvent::QueueFinished)?;

    let heard = device.heard();
    let one_second = usize::from(TONE_RATE);
    let worst = (0..TONE_RATE)
        .zip(heard.as_chunks::<STEREO>().0)
        .map(|(frame, heard)| {
            let angle = TAU * TONE_FREQUENCY * f32::from(frame) / f32::from(TONE_RATE);
            ((heard[0] - TONE_LEVEL * angle.sin()).abs(), frame)
        })
        .fold(
            (0.0, 0),
            |worst, one| if one.0 > worst.0 { one } else { worst },
        );
    assert!(heard.len() >= one_second * STEREO, "heard {}", heard.len());
    assert!(worst.0 < INAUDIBLE, "worst difference {worst:?}");
    Ok(())
}

#[test]
fn six_seconds_of_both_songs_sound_together_without_a_dip() -> TestResult {
    let (old, new) = (song("old")?, song("new")?);
    let songs = listen(
        &[(&old, Clip::Level(OLD)), (&new, Clip::Level(NEW))],
        SIX_SECONDS,
    )?;

    songs.engine.send(Command::Play(queue(&[&old, &new])?))?;
    wait_for(&songs.events, &PlaybackEvent::QueueFinished)?;

    let heard = songs.device.heard();
    let overlap = samples_in(Duration::from_secs(SIX_SECONDS.into()));
    let length = samples_in(LEVEL_CLIP);
    let (old, new) = (level_sample(OLD), level_sample(NEW));
    assert!(close(heard[length - overlap - 1], old));
    assert!(close(heard[length - overlap], old));
    assert!(close(
        heard[length - overlap / 2],
        (old + new) * FRAC_1_SQRT_2
    ));
    assert!(close(heard[length], new));
    assert!(close(heard[2 * length - overlap - 1], new));
    assert!(
        heard[2 * length - overlap..]
            .iter()
            .all(|sample| close(*sample, 0.0))
    );
    Ok(())
}

#[test]
fn pausing_halfway_silences_both_and_resumes_both() -> TestResult {
    let (old, new) = (song("old")?, song("new")?);
    let songs = listen(
        &[(&old, Clip::Level(OLD)), (&new, Clip::Level(NEW))],
        SIX_SECONDS,
    )?;
    songs.engine.send(Command::Play(queue(&[&old, &new])?))?;
    wait_for(&songs.events, &started(&new.id))?;

    songs.engine.send(Command::Pause)?;
    wait_for(&songs.events, &PAUSED)?;
    std::thread::sleep(SETTLE);
    let paused_at = songs.device.consumed_samples();
    std::thread::sleep(SETTLE);
    assert_eq!(songs.device.consumed_samples(), paused_at);

    songs.engine.send(Command::Resume)?;
    wait_for(&songs.events, &PlaybackEvent::QueueFinished)?;

    let heard: Vec<f32> = songs
        .device
        .heard()
        .into_iter()
        .filter(|sample| *sample != 0.0)
        .collect();
    let overlap = samples_in(Duration::from_secs(SIX_SECONDS.into()));
    let length = samples_in(LEVEL_CLIP);
    let (old, new) = (level_sample(OLD), level_sample(NEW));
    assert_eq!(heard.len(), 2 * length - overlap);
    assert!(close(
        heard[length - overlap / 2],
        (old + new) * FRAC_1_SQRT_2
    ));
    Ok(())
}

#[test]
fn the_new_song_is_announced_when_it_sounds_and_not_when_it_is_prepared() -> TestResult {
    let (old, new) = (song("old")?, song("new")?);
    let songs = listen(&[(&old, Clip::Level(OLD)), (&new, Clip::Level(NEW))], 0)?;
    songs.engine.send(Command::Play(queue(&[&old, &new])?))?;

    let seen = wait_for(&songs.events, &started(&new.id))?;

    let last_position = seen.iter().rev().find_map(|event| match event {
        PlaybackEvent::Progress { position } => Some(*position),
        _ => None,
    });
    assert!(last_position >= Some(ALMOST_THE_END), "{last_position:?}");
    assert_eq!(seen.iter().filter(|event| **event == PLAYING).count(), 1);
    Ok(())
}

#[test]
fn the_next_song_is_opened_shortly_before_it_is_needed() -> TestResult {
    let (old, new) = (song("old")?, song("new")?);
    let songs = listen(&[(&old, Clip::Level(OLD)), (&new, Clip::Level(NEW))], 0)?;
    songs.engine.send(Command::Play(queue(&[&old, &new])?))?;
    wait_for(&songs.events, &started(&old.id))?;
    assert!(songs.opened.recv_timeout(EVENT_TIMEOUT).is_ok());
    assert_eq!(songs.opened.try_recv(), Err(TryRecvError::Empty));

    assert!(songs.opened.recv_timeout(EVENT_TIMEOUT).is_ok());

    assert!(songs.device.consumed_samples() < samples_in(LEVEL_CLIP));
    assert!(songs.device.consumed_samples() + samples_in(NEAR_THE_END) > samples_in(LEVEL_CLIP));
    Ok(())
}

#[test]
fn changing_what_follows_throws_away_what_was_prepared() -> TestResult {
    let (old, new, newest) = (song("old")?, song("new")?, song("newest")?);
    let songs = listen(
        &[
            (&old, Clip::Level(OLD)),
            (&new, Clip::Level(NEW)),
            (&newest, Clip::Level(NEWEST)),
        ],
        SIX_SECONDS,
    )?;
    songs.engine.send(Command::Play(queue(&[&old, &new])?))?;
    wait_until(|| songs.device.consumed_samples() > samples_in(Duration::from_secs(8)))?;
    assert_eq!(opened_count(&songs.opened), 2);

    songs.engine.send(Command::Insert {
        tracks: vec![newest.clone()],
        placement: QueuePlacement::Next,
    })?;
    let seen = wait_for(&songs.events, &started(&newest.id))?;

    assert!(!seen.contains(&started(&new.id)));
    wait_until(|| songs.device.consumed_samples() > samples_in(LEVEL_CLIP))?;
    let heard = songs.device.heard();
    let overlap = samples_in(Duration::from_secs(SIX_SECONDS.into()));
    let halfway = (level_sample(OLD) + level_sample(NEWEST)) * FRAC_1_SQRT_2;
    assert!(close(heard[samples_in(LEVEL_CLIP) - overlap / 2], halfway));
    Ok(())
}

#[test]
fn skipping_by_hand_changes_at_once() -> TestResult {
    let (old, new) = (song("old")?, song("new")?);
    let songs = listen(
        &[(&old, Clip::Level(OLD)), (&new, Clip::Level(NEW))],
        SIX_SECONDS,
    )?;
    songs.engine.send(Command::Play(queue(&[&old, &new])?))?;
    wait_until(|| songs.device.consumed_samples() > samples_in(Duration::from_secs(8)))?;

    songs.engine.send(Command::Next)?;
    wait_for(&songs.events, &started(&new.id))?;
    wait_until(|| close(songs.device.latest_sample(), level_sample(NEW)))?;

    let (old, new) = (level_sample(OLD), level_sample(NEW));
    assert!(
        songs
            .device
            .heard()
            .iter()
            .all(|sample| [old, new, 0.0].iter().any(|level| close(*sample, *level)))
    );
    Ok(())
}

#[test]
fn seeking_during_the_overlap_moves_the_new_song_and_drops_the_old_one() -> TestResult {
    let (old, new) = (song("old")?, song("new")?);
    let songs = listen(
        &[(&old, Clip::Level(OLD)), (&new, Clip::Level(NEW))],
        SIX_SECONDS,
    )?;
    songs.engine.send(Command::Play(queue(&[&old, &new])?))?;
    wait_for(&songs.events, &started(&new.id))?;

    songs.engine.send(Command::Seek(Duration::from_secs(1)))?;

    wait_for(&songs.events, &PLAYING)?;
    wait_until(|| close(songs.device.latest_sample(), level_sample(NEW)))?;
    Ok(())
}

#[test]
fn the_volume_changes_both_songs_during_the_overlap() -> TestResult {
    let (old, new) = (song("old")?, song("new")?);
    let songs = listen(
        &[(&old, Clip::Level(OLD)), (&new, Clip::Level(NEW))],
        SIX_SECONDS,
    )?;
    songs.engine.send(Command::Play(queue(&[&old, &new])?))?;
    wait_for(&songs.events, &started(&new.id))?;
    assert!(songs.device.latest_sample() > level_sample(NEW));

    songs.engine.send(Command::SetVolume(Volume::MUTED))?;

    wait_until(|| songs.device.latest_sample() == 0.0)?;
    let silenced = songs.device.consumed_samples();
    wait_until(|| songs.device.consumed_samples() > silenced + samples_in(Duration::from_secs(1)))?;
    assert!(close(songs.device.latest_sample(), 0.0));
    Ok(())
}

#[test]
fn a_podcast_follows_without_an_overlap() -> TestResult {
    let (old, mut new) = (song("old")?, song("new")?);
    new.origin = TrackOrigin::Podcast;
    let songs = listen(
        &[(&old, Clip::Level(OLD)), (&new, Clip::Level(NEW))],
        SIX_SECONDS,
    )?;
    songs.engine.send(Command::Play(queue(&[&old, &new])?))?;

    wait_for(&songs.events, &PlaybackEvent::QueueFinished)?;

    let heard = songs.device.heard();
    let length = samples_in(LEVEL_CLIP);
    assert!(close(heard[length - 1], level_sample(OLD)));
    assert!(close(heard[length], level_sample(NEW)));
    Ok(())
}

#[test]
fn a_repeated_song_starts_again_without_a_silence() -> TestResult {
    let only = song("only")?;
    let songs = listen(&[(&only, Clip::Level(OLD))], SIX_SECONDS)?;
    let mut queue = queue(&[&only])?;
    queue.set_repeat(RepeatMode::One);
    songs.engine.send(Command::Play(queue))?;

    wait_for(&songs.events, &started(&only.id))?;
    wait_for(&songs.events, &started(&only.id))?;
    wait_until(|| songs.device.consumed_samples() > samples_in(LEVEL_CLIP) + 1)?;

    let heard = songs.device.heard();
    let around = samples_in(LEVEL_CLIP);
    assert!(
        heard[..=around]
            .iter()
            .all(|sample| close(*sample, level_sample(OLD)))
    );
    Ok(())
}

#[test]
fn a_next_song_that_cannot_be_opened_fails_when_its_turn_comes() -> TestResult {
    let (old, missing, last) = (song("old")?, song("missing")?, song("last")?);
    let songs = listen(
        &[
            (&old, Clip::Level(OLD)),
            (&missing, Clip::Missing),
            (&last, Clip::Level(NEW)),
        ],
        SIX_SECONDS,
    )?;
    songs
        .engine
        .send(Command::Play(queue(&[&old, &missing, &last])?))?;

    let seen = wait_for(&songs.events, &started(&last.id))?;

    assert!(seen.iter().any(
        |event| matches!(event, PlaybackEvent::TrackFailed { track, .. } if *track == missing.id)
    ));
    let heard = songs.device.heard();
    assert!(
        heard[..samples_in(LEVEL_CLIP)]
            .iter()
            .all(|sample| close(*sample, level_sample(OLD)))
    );
    Ok(())
}

#[test]
fn a_next_song_that_needs_a_conversion_is_prepared_converted() -> TestResult {
    let (old, new) = (song("old")?, song("new")?);
    let songs = listen(
        &[
            (&old, Clip::Level(OLD)),
            (&new, Clip::DolbyUnlessConverted(LEVEL_CLIP)),
        ],
        0,
    )?;
    songs.engine.send(Command::Play(queue(&[&old, &new])?))?;

    let seen = wait_for(&songs.events, &started(&new.id))?;

    assert_eq!(seen.iter().filter(|event| **event == PLAYING).count(), 1);
    let renditions: Vec<Rendition> = songs.opened.try_iter().map(|open| open.rendition).collect();
    assert_eq!(
        renditions,
        [
            Rendition::Preferred,
            Rendition::Preferred,
            Rendition::Compatible
        ]
    );
    Ok(())
}

#[test]
fn a_last_song_without_any_sound_still_ends_the_queue() -> TestResult {
    let (old, mut silent) = (song("old")?, song("silent")?);
    silent.duration = None;
    let songs = listen(&[(&old, Clip::Level(OLD)), (&silent, Clip::Silent)], 0)?;
    songs.engine.send(Command::Play(queue(&[&old, &silent])?))?;

    wait_for(&songs.events, &PlaybackEvent::QueueFinished)?;
    Ok(())
}

#[test]
fn a_song_of_unknown_length_fades_no_more_than_a_third_of_it() -> TestResult {
    let (mut old, mut new) = (song("old")?, song("new")?);
    (old.duration, new.duration) = (None, None);
    let songs = listen(
        &[(&old, Clip::Level(OLD)), (&new, Clip::Level(NEW))],
        TWELVE_SECONDS,
    )?;
    songs.engine.send(Command::Play(queue(&[&old, &new])?))?;

    wait_for(&songs.events, &started(&new.id))?;
    wait_until(|| songs.device.consumed_samples() > samples_in(LEVEL_CLIP))?;

    let heard = songs.device.heard();
    let unfaded = samples_in(LEVEL_CLIP * 2 / 3) - 1;
    assert!(
        heard[..unfaded]
            .iter()
            .all(|sample| close(*sample, level_sample(OLD)))
    );
    assert!(!close(
        heard[samples_in(Duration::from_secs(17))],
        level_sample(OLD)
    ));
    Ok(())
}

#[test]
fn a_song_that_arrives_late_stays_silent_while_paused() -> TestResult {
    let (old, new) = (song("old")?, song("new")?);
    let (songs, _opened) = FakeSource::new(
        &[(&old, Clip::Level(OLD)), (&new, Clip::Level(NEW))],
        Offsets::Honored,
    );
    let (arrive, arrives) = mpsc::channel();
    let source = LateSource {
        songs,
        late: new.id.clone(),
        arrives: Mutex::new(arrives),
    };
    let (output, device) = FakeOutput::ramp(Pace::Fast)?;
    let (engine, events) = spawn(output, source)?;
    engine.send(Command::Play(queue(&[&old, &new])?))?;
    wait_for(&events, &PLAYING)?;
    wait_for(&events, &LOADING)?;

    engine.send(Command::Pause)?;
    arrive.send(())?;
    wait_for(&events, &PAUSED)?;
    thread::sleep(SETTLE);

    assert!(
        !device
            .heard()
            .iter()
            .any(|sample| close(*sample, level_sample(NEW)))
    );
    engine.send(Command::Resume)?;
    wait_until(|| close(device.latest_sample(), level_sample(NEW)))
}
