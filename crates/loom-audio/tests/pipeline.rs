use std::{
    error::Error,
    fs::File,
    io::Cursor,
    num::{NonZeroU16, NonZeroU32},
    path::{Path, PathBuf},
    time::Duration,
};

use loom_audio::{AudioFormat, ChannelCount, Codecs, DecodeError, Decoder, Pipeline, SampleRate};

type TestResult = Result<(), Box<dyn Error>>;

const FIXTURE: &str = "tests/fixtures/sine_44100_stereo.flac";
const OPUS_FIXTURE: &str = "tests/fixtures/sine_48000_stereo.opus";
const CENTER_FIXTURE: &str = "tests/fixtures/center_8000_5_1.flac";
const CENTER_SAMPLE_RATE: u32 = 8_000;
const OPUS_SAMPLE_RATE: u32 = 48_000;
const FIXTURE_DURATION: Duration = Duration::from_secs(2);
const FIXTURE_SAMPLE_RATE: u32 = 44_100;
const DEVICE_SAMPLE_RATE: u32 = 48_000;
const STEREO: NonZeroU16 = NonZeroU16::new(2).unwrap();
const FRAME_COUNT_TOLERANCE: f64 = 0.001;
const GARBAGE_LENGTH: usize = 64 * 1024;
const GARBAGE_BYTE: u8 = 0x5A;

fn fixture_path(fixture: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(fixture)
}

fn stereo_format(sample_rate: u32) -> Result<AudioFormat, Box<dyn Error>> {
    Ok(AudioFormat {
        sample_rate: SampleRate(NonZeroU32::new(sample_rate).ok_or("zero sample rate")?),
        channels: ChannelCount(STEREO),
    })
}

fn render_fixture(fixture: &str, output: AudioFormat) -> Result<Vec<f32>, Box<dyn Error>> {
    let decoder = Decoder::open(File::open(fixture_path(fixture))?, &Codecs::default())?;
    let mut pipeline = Pipeline::new(decoder, output)?;
    let mut samples = Vec::new();
    while let Some(block) = pipeline.next_block()? {
        samples.extend_from_slice(block);
    }
    Ok(samples)
}

fn expected_frames(sample_rate: u32) -> f64 {
    FIXTURE_DURATION.as_secs_f64() * f64::from(sample_rate)
}

fn frame_count(samples: &[f32]) -> usize {
    samples.len() / usize::from(STEREO.get())
}

fn frame_count_f64(samples: &[f32]) -> f64 {
    f64::from(u32::try_from(frame_count(samples)).unwrap_or(u32::MAX))
}

#[test]
fn resamples_a_44_1_khz_flac_to_48_khz_without_changing_its_duration() -> TestResult {
    let samples = render_fixture(FIXTURE, stereo_format(DEVICE_SAMPLE_RATE)?)?;

    let expected = expected_frames(DEVICE_SAMPLE_RATE);
    let deviation = (frame_count_f64(&samples) - expected).abs() / expected;
    assert!(
        deviation <= FRAME_COUNT_TOLERANCE,
        "rendered {} frames, expected {expected}",
        frame_count(&samples)
    );
    Ok(())
}

#[test]
fn keeps_the_exact_frame_count_when_the_device_matches_the_source_rate() -> TestResult {
    let samples = render_fixture(FIXTURE, stereo_format(FIXTURE_SAMPLE_RATE)?)?;

    let expected = FIXTURE_DURATION.as_secs() * u64::from(FIXTURE_SAMPLE_RATE);
    assert_eq!(u64::try_from(frame_count(&samples))?, expected);
    Ok(())
}

#[test]
fn reports_the_source_format_of_the_fixture() -> TestResult {
    let decoder = Decoder::open(File::open(fixture_path(FIXTURE))?, &Codecs::default())?;

    assert_eq!(decoder.format(), stereo_format(FIXTURE_SAMPLE_RATE)?);
    Ok(())
}

#[test]
fn decodes_an_ogg_opus_fixture_to_pcm_matching_its_duration() -> TestResult {
    let samples = render_fixture(OPUS_FIXTURE, stereo_format(OPUS_SAMPLE_RATE)?)?;

    let expected = FIXTURE_DURATION.as_secs() * u64::from(OPUS_SAMPLE_RATE);
    assert_eq!(u64::try_from(frame_count(&samples))?, expected);
    Ok(())
}

#[test]
fn a_sound_only_in_the_center_of_a_5_1_file_is_heard_equally_on_both_sides() -> TestResult {
    let samples = render_fixture(CENTER_FIXTURE, stereo_format(CENTER_SAMPLE_RATE)?)?;

    assert!(samples.iter().any(|sample| *sample != 0.0));
    assert!(
        samples
            .chunks_exact(usize::from(STEREO.get()))
            .all(|frame| frame.first() == frame.last())
    );
    Ok(())
}

#[test]
fn rejects_undecodable_input_with_a_decode_error() {
    let garbage = Cursor::new(vec![GARBAGE_BYTE; GARBAGE_LENGTH]);

    let outcome = Decoder::open(garbage, &Codecs::default());

    assert!(
        matches!(
            outcome,
            Err(DecodeError::Unsupported(_) | DecodeError::Io(_))
        ),
        "unexpected outcome: {:?}",
        outcome.err()
    );
}

#[test]
fn rejects_empty_input_with_a_decode_error() {
    let outcome = Decoder::open(Cursor::new(Vec::new()), &Codecs::default());

    assert!(outcome.is_err());
}
