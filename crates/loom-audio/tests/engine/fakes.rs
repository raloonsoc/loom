use std::{
    collections::HashMap,
    error::Error,
    fs,
    io::Cursor,
    num::{NonZeroU16, NonZeroU32},
    path::Path,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicU32, AtomicUsize, Ordering},
        mpsc::{self, Receiver, Sender, TryRecvError},
    },
    thread,
    time::Duration,
};

use loom_audio::{
    AudioFormat, AudioOutput, ChannelCount, OpenedTrack, OutputError, Rendition, SampleConsumer,
    SampleRate, StreamError, TrackSource,
};
use loom_domain::{
    ArtistCredits, AuthenticatedUrl, Favorite, IdError, OutputRoute, Rating, ReplayGain,
    RouteEndpoint, StreamQuality, Track, TrackFormat, TrackId, TrackOrigin,
};

pub const RAMP_SAMPLE_RATE: u32 = 8_000;
pub const RAMP_STEP: i16 = 1_000;
const FIXTURE: &str = "tests/fixtures/sine_44100_stereo.flac";
const FIXTURE_SAMPLE_RATE: u32 = 44_100;
const DOLBY_FIXTURE: &str = "tests/fixtures/sine_48000_mono_ac3.mp4";
const FIRST_HALF_FIXTURE: &str = "tests/fixtures/tone_first_half_44100.flac";
const SECOND_HALF_FIXTURE: &str = "tests/fixtures/tone_second_half_48000.flac";
const MONO: u16 = 1;
const STEREO: u16 = 2;
const BYTES_PER_SAMPLE: u16 = 2;
const BITS_PER_SAMPLE: u16 = 16;
const PCM_FORMAT_TAG: u16 = 1;
const FMT_CHUNK_SIZE: u32 = 16;
const RIFF_HEADER_REMAINDER: u32 = 36;
const WAV_HEADER_LENGTH: usize = 44;
const GARBAGE_LENGTH: usize = 4 * 1024;
const GARBAGE_BYTE: u8 = 0x5A;
const CALLBACK_AUDIO: Duration = Duration::from_millis(20);
const FAST_FORWARD: u32 = 10;
const NANOS_PER_SECOND: u128 = 1_000_000_000;
const I16_SCALE: f32 = 32_768.0;
pub const LEVEL_CLIP: Duration = Duration::from_secs(20);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pace {
    Realtime,
    Fast,
}

impl Pace {
    fn callback_period(self) -> Duration {
        match self {
            Self::Realtime => CALLBACK_AUDIO,
            Self::Fast => CALLBACK_AUDIO / FAST_FORWARD,
        }
    }
}

enum Control {
    Start(SampleConsumer),
    Stop,
    Suspend,
    Resume,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rest {
    Suspended,
    Resumed,
}

enum FirstSample {
    Pending,
    Reported,
}

pub struct FakeOutput {
    format: AudioFormat,
    control: Sender<Control>,
    endpoint: Arc<Mutex<RouteEndpoint>>,
    refused: Vec<Rest>,
    rests: Arc<Mutex<Vec<Rest>>>,
}

impl FakeOutput {
    pub fn refusing(mut self, refused: &[Rest]) -> Self {
        self.refused = refused.to_vec();
        self
    }

    fn rest(&self, rest: Rest, control: Control) -> Result<(), OutputError> {
        self.rests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(rest);
        if self.refused.contains(&rest) {
            return Err(OutputError::UnsupportedConfig);
        }
        self.control
            .send(control)
            .map_err(|_| OutputError::NoDevice)
    }

    pub fn routed(self, endpoint: RouteEndpoint) -> Self {
        *self.endpoint.lock().unwrap_or_else(PoisonError::into_inner) = endpoint;
        self
    }

    pub fn endpoint(&self) -> Arc<Mutex<RouteEndpoint>> {
        Arc::clone(&self.endpoint)
    }
}

#[derive(Default)]
struct Levels {
    loudest: AtomicU32,
    latest: AtomicU32,
}

impl Levels {
    fn record(&self, samples: &[f32]) {
        let Some(latest) = samples.last() else {
            return;
        };
        let loudest = samples
            .iter()
            .map(|sample| sample.abs())
            .fold(0.0, f32::max);
        self.loudest.fetch_max(loudest.to_bits(), Ordering::SeqCst);
        self.latest.store(latest.abs().to_bits(), Ordering::SeqCst);
    }
}

pub struct FakeDevice {
    heard: Arc<Mutex<Vec<f32>>>,
    consumed: Arc<AtomicUsize>,
    levels: Arc<Levels>,
    rests: Arc<Mutex<Vec<Rest>>>,
    pub first_samples: Receiver<f32>,
}

impl FakeDevice {
    pub fn heard(&self) -> Vec<f32> {
        self.heard
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn rests(&self) -> Vec<Rest> {
        self.rests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn consumed_samples(&self) -> usize {
        self.consumed.load(Ordering::SeqCst)
    }

    pub fn loudest_sample(&self) -> f32 {
        f32::from_bits(self.levels.loudest.load(Ordering::SeqCst))
    }

    pub fn latest_sample(&self) -> f32 {
        f32::from_bits(self.levels.latest.load(Ordering::SeqCst))
    }
}

impl FakeOutput {
    pub fn ramp(pace: Pace) -> Result<(Self, FakeDevice), Box<dyn Error>> {
        Self::new(format(RAMP_SAMPLE_RATE, MONO)?, pace)
    }

    pub fn fixture(pace: Pace) -> Result<(Self, FakeDevice), Box<dyn Error>> {
        Self::new(format(FIXTURE_SAMPLE_RATE, STEREO)?, pace)
    }

    fn new(format: AudioFormat, pace: Pace) -> Result<(Self, FakeDevice), Box<dyn Error>> {
        let (control, controls) = mpsc::channel();
        let (first_sample, first_samples) = mpsc::channel();
        let consumed = Arc::new(AtomicUsize::new(0));
        let levels = Arc::new(Levels::default());
        let rests = Arc::new(Mutex::new(Vec::new()));
        let callback_samples = samples_for(format, CALLBACK_AUDIO);
        let device_consumed = Arc::clone(&consumed);
        let device_levels = Arc::clone(&levels);
        let heard = Arc::new(Mutex::new(Vec::new()));
        let device_heard = Arc::clone(&heard);
        thread::Builder::new()
            .name("fake-audio-device".into())
            .spawn(move || {
                run_device(
                    &controls,
                    &device_consumed,
                    (&device_levels, &device_heard),
                    &first_sample,
                    callback_samples,
                    pace,
                );
            })?;
        Ok((
            Self {
                format,
                control,
                endpoint: Arc::new(Mutex::new(RouteEndpoint::Other)),
                refused: Vec::new(),
                rests: Arc::clone(&rests),
            },
            FakeDevice {
                heard,
                consumed,
                levels,
                rests,
                first_samples,
            },
        ))
    }
}

impl AudioOutput for FakeOutput {
    fn format(&self) -> AudioFormat {
        self.format
    }

    fn route(&self) -> OutputRoute {
        OutputRoute {
            endpoint: *self.endpoint.lock().unwrap_or_else(PoisonError::into_inner),
            channels: STEREO,
            device: None,
        }
    }

    fn start(&mut self, samples: SampleConsumer) -> Result<(), OutputError> {
        self.control
            .send(Control::Start(samples))
            .map_err(|_| OutputError::NoDevice)
    }

    fn stop(&mut self) {
        self.control.send(Control::Stop).unwrap_or_default();
    }

    fn suspend(&mut self) -> Result<(), OutputError> {
        self.rest(Rest::Suspended, Control::Suspend)
    }

    fn resume(&mut self) -> Result<(), OutputError> {
        self.rest(Rest::Resumed, Control::Resume)
    }
}

fn run_device(
    controls: &Receiver<Control>,
    played: &AtomicUsize,
    (levels, heard): (&Levels, &Mutex<Vec<f32>>),
    first_sample: &Sender<f32>,
    callback_samples: usize,
    pace: Pace,
) {
    let mut current: Option<(SampleConsumer, FirstSample)> = None;
    let mut buffer = vec![0.0_f32; callback_samples];
    let mut running = true;
    loop {
        loop {
            match controls.try_recv() {
                Ok(Control::Start(consumer)) => {
                    current = Some((consumer, FirstSample::Pending));
                    running = true;
                }
                Ok(Control::Stop) => current = None,
                Ok(Control::Suspend) => running = false,
                Ok(Control::Resume) => running = true,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }
        if running && let Some((consumer, first)) = current.as_mut() {
            let written = consumer.fill(&mut buffer);
            played.fetch_add(written, Ordering::SeqCst);
            levels.record(&buffer[..written]);
            let mut heard = heard.lock().unwrap_or_else(PoisonError::into_inner);
            if written > 0 || !heard.is_empty() {
                heard.extend_from_slice(&buffer);
            }
            if written > 0 && matches!(first, FirstSample::Pending) {
                *first = FirstSample::Reported;
                first_sample.send(buffer[0]).unwrap_or_default();
            }
        }
        thread::sleep(pace.callback_period());
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clip {
    Fixture,
    Ramp(Duration),
    Level(i16),
    Half(Half),
    Garbage,
    Silent,
    Dolby,
    DolbyUnlessConverted(Duration),
    Missing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Half {
    First,
    Second,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Offsets {
    Honored,
    Ignored,
}

pub struct FakeSource {
    originals: bool,
    clips: HashMap<TrackId, Clip>,
    offsets: Offsets,
    opened: Sender<Opened>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Opened {
    pub position: Duration,
    pub quality: StreamQuality,
    pub rendition: Rendition,
}

impl FakeSource {
    pub fn new(clips: &[(&Track, Clip)], offsets: Offsets) -> (Self, Receiver<Opened>) {
        let (opened, opens) = mpsc::channel();
        let clips = clips
            .iter()
            .map(|(track, clip)| (track.id.clone(), *clip))
            .collect();
        (
            Self {
                originals: false,
                clips,
                offsets,
                opened,
            },
            opens,
        )
    }

    pub fn with_originals(mut self) -> Self {
        self.originals = true;
        self
    }
}

impl TrackSource for FakeSource {
    fn original(&self, track: &Track) -> Option<AuthenticatedUrl> {
        self.originals
            .then(|| AuthenticatedUrl::new(format!("http://original/{}", track.id)))
    }

    fn open(
        &self,
        track: &Track,
        position: Duration,
        quality: StreamQuality,
        rendition: Rendition,
    ) -> Result<OpenedTrack, StreamError> {
        self.opened
            .send(Opened {
                position,
                quality,
                rendition,
            })
            .unwrap_or_default();
        let starts_at = match self.offsets {
            Offsets::Honored => position,
            Offsets::Ignored => Duration::ZERO,
        };
        let bytes = match self.clips.get(&track.id) {
            Some(Clip::Fixture) => fixture(FIXTURE)?,
            Some(Clip::Dolby) => fixture(DOLBY_FIXTURE)?,
            Some(Clip::DolbyUnlessConverted(duration)) => match rendition {
                Rendition::Preferred => fixture(DOLBY_FIXTURE)?,
                Rendition::Compatible => ramp_wav(starts_at, *duration),
            },
            Some(Clip::Ramp(duration)) => ramp_wav(starts_at, *duration),
            Some(Clip::Half(Half::First)) => fixture(FIRST_HALF_FIXTURE)?,
            Some(Clip::Half(Half::Second)) => fixture(SECOND_HALF_FIXTURE)?,
            Some(Clip::Level(level)) => level_wav(*level),
            Some(Clip::Silent) => wav(&[]),
            Some(Clip::Garbage) => vec![GARBAGE_BYTE; GARBAGE_LENGTH],
            Some(Clip::Missing) | None => return Err(StreamError::HttpStatus(404)),
        };
        Ok(OpenedTrack {
            reader: Box::new(Cursor::new(bytes)),
            starts_at,
        })
    }
}

fn fixture(path: &str) -> Result<Vec<u8>, StreamError> {
    fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).map_err(|_| StreamError::Connection)
}

pub fn track(id: &str) -> Result<Track, IdError> {
    Ok(Track {
        id: TrackId::try_from(id)?,
        title: id.to_owned(),
        album: None,
        album_id: None,
        artists: ArtistCredits::default(),
        album_artists: ArtistCredits::default(),
        contributors: Vec::new(),
        track_number: None,
        disc_number: None,
        year: None,
        genre: None,
        duration: None,
        cover_art: None,
        rating: Rating::Unrated,
        favorite: Favorite::Unstarred,
        replay_gain: ReplayGain::default(),
        format: TrackFormat::default(),
        last_played: None,
        origin: TrackOrigin::Library,
    })
}

pub fn ramp_sample_at(position: Duration) -> f32 {
    f32::from(ramp_value(frames_at(RAMP_SAMPLE_RATE, position))) / I16_SCALE
}

fn ramp_value(frame: u64) -> i16 {
    i16::try_from(frame / u64::from(RAMP_SAMPLE_RATE))
        .unwrap_or(i16::MAX)
        .saturating_mul(RAMP_STEP)
}

fn ramp_wav(from: Duration, to: Duration) -> Vec<u8> {
    let first = frames_at(RAMP_SAMPLE_RATE, from);
    let last = frames_at(RAMP_SAMPLE_RATE, to);
    wav(&(first..last)
        .flat_map(|frame| ramp_value(frame).to_le_bytes())
        .collect::<Vec<u8>>())
}

pub fn level_sample(value: i16) -> f32 {
    f32::from(value) / I16_SCALE
}

fn level_wav(value: i16) -> Vec<u8> {
    let frames = frames_at(RAMP_SAMPLE_RATE, LEVEL_CLIP);
    wav(&(0..frames)
        .flat_map(|_| value.to_le_bytes())
        .collect::<Vec<u8>>())
}

fn wav(samples: &[u8]) -> Vec<u8> {
    let data_size = u32::try_from(samples.len()).unwrap_or(u32::MAX);
    let mut wav = Vec::with_capacity(samples.len() + WAV_HEADER_LENGTH);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(RIFF_HEADER_REMAINDER + data_size).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&FMT_CHUNK_SIZE.to_le_bytes());
    wav.extend_from_slice(&PCM_FORMAT_TAG.to_le_bytes());
    wav.extend_from_slice(&MONO.to_le_bytes());
    wav.extend_from_slice(&RAMP_SAMPLE_RATE.to_le_bytes());
    wav.extend_from_slice(&(RAMP_SAMPLE_RATE * u32::from(BYTES_PER_SAMPLE)).to_le_bytes());
    wav.extend_from_slice(&BYTES_PER_SAMPLE.to_le_bytes());
    wav.extend_from_slice(&BITS_PER_SAMPLE.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_size.to_le_bytes());
    wav.extend_from_slice(samples);
    wav
}

fn frames_at(sample_rate: u32, position: Duration) -> u64 {
    u64::try_from(position.as_nanos() * u128::from(sample_rate) / NANOS_PER_SECOND)
        .unwrap_or(u64::MAX)
}

fn samples_for(format: AudioFormat, duration: Duration) -> usize {
    let frames = frames_at(format.sample_rate.0.get(), duration);
    usize::try_from(frames).unwrap_or(usize::MAX) * usize::from(format.channels)
}

fn format(sample_rate: u32, channels: u16) -> Result<AudioFormat, Box<dyn Error>> {
    Ok(AudioFormat {
        sample_rate: SampleRate(NonZeroU32::new(sample_rate).ok_or("zero sample rate")?),
        channels: ChannelCount(NonZeroU16::new(channels).ok_or("zero channels")?),
    })
}
