use std::{
    error::Error,
    fs::File,
    io::Cursor,
    num::{NonZeroU16, NonZeroU32},
    path::{Path, PathBuf},
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

use loom_audio::{
    AudioFormat, AudioOutput, ChannelCount, Codecs, DecodeError, DeviceOutput, OutputError,
    PipelineError, Playback, PlaybackError, SampleConsumer, SampleRate,
};

type TestResult = Result<(), Box<dyn Error>>;

const FIXTURE: &str = "tests/fixtures/sine_44100_stereo.flac";
const FIXTURE_DURATION: Duration = Duration::from_secs(2);
const DEVICE_SAMPLE_RATE: NonZeroU32 = NonZeroU32::new(48_000).unwrap();
const STEREO: NonZeroU16 = NonZeroU16::new(2).unwrap();
const CALLBACK_SAMPLES: usize = 1_024;
const DRAIN_DEADLINE: Duration = Duration::from_secs(10);
const UNDERRUN_BACKOFF: Duration = Duration::from_millis(1);
const DRAIN_SETTLE: Duration = Duration::from_millis(600);
const GARBAGE_LENGTH: usize = 4 * 1024;

fn fixture_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURE)
}

struct FakeOutput {
    format: AudioFormat,
    samples: Option<SampleConsumer>,
}

impl FakeOutput {
    fn stereo_48_khz() -> Self {
        Self {
            format: AudioFormat {
                sample_rate: SampleRate(DEVICE_SAMPLE_RATE),
                channels: ChannelCount(STEREO),
            },
            samples: None,
        }
    }

    fn drain(&mut self) -> Result<usize, Box<dyn Error>> {
        let samples = self.samples.as_mut().ok_or("output never started")?;
        let deadline = Instant::now() + DRAIN_DEADLINE;
        let mut callback = [0.0_f32; CALLBACK_SAMPLES];
        let mut played = 0;
        while !samples.is_exhausted() {
            if Instant::now() > deadline {
                return Err("playback did not finish in time".into());
            }
            let written = samples.fill(&mut callback);
            if written == 0 {
                thread::sleep(UNDERRUN_BACKOFF);
            }
            played += written;
        }
        Ok(played)
    }
}

impl AudioOutput for FakeOutput {
    fn format(&self) -> AudioFormat {
        self.format
    }

    fn start(&mut self, samples: SampleConsumer) -> Result<(), OutputError> {
        self.samples = Some(samples);
        Ok(())
    }
}

#[test]
fn plays_the_whole_fixture_through_the_output_at_the_device_rate() -> TestResult {
    let mut output = FakeOutput::stereo_48_khz();
    let playback = Playback::start(
        File::open(fixture_path())?,
        Arc::new(Codecs::default()),
        &mut output,
    )?;

    let played_frames = output.drain()? / usize::from(STEREO.get());

    playback.join()?;
    let expected = FIXTURE_DURATION.as_secs() * u64::from(DEVICE_SAMPLE_RATE.get());
    assert_eq!(u64::try_from(played_frames)?, expected);
    Ok(())
}

#[test]
fn reports_a_decode_error_from_the_decoder_thread() -> TestResult {
    let mut output = FakeOutput::stereo_48_khz();
    let playback = Playback::start(
        Cursor::new(vec![0_u8; GARBAGE_LENGTH]),
        Arc::new(Codecs::default()),
        &mut output,
    )?;

    let outcome = playback.join();

    assert!(
        matches!(
            outcome,
            Err(PlaybackError::Pipeline(PipelineError::Decode(
                DecodeError::Unsupported(_) | DecodeError::Io(_)
            )))
        ),
        "unexpected outcome: {outcome:?}"
    );
    Ok(())
}

#[test]
#[ignore = "plays the fixture through the default audio device"]
fn plays_the_fixture_through_the_default_audio_device() -> TestResult {
    let mut output = DeviceOutput::open_default()?;
    let playback = Playback::start(
        File::open(fixture_path())?,
        Arc::new(Codecs::default()),
        &mut output,
    )?;

    playback.join()?;
    thread::sleep(DRAIN_SETTLE);
    let errors: Vec<OutputError> = output.stream_errors().collect();
    assert!(errors.is_empty(), "output reported {errors:?}");
    Ok(())
}
