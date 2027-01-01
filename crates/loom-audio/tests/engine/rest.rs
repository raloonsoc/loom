use std::{
    sync::{Arc, mpsc},
    thread,
    time::{Duration, Instant},
};

use loom_audio::{Codecs, Command, Engine, EngineOptions, OutputError, StreamTiming};
use loom_domain::PlaybackEvent;

use super::fakes::{Clip, FakeDevice, FakeOutput, FakeSource, Offsets, Pace, Rest, track};
use super::{
    LOADING, LONG_CLIP, PAUSED, PLAYING, SEEK_TARGET, SETTLE, TestResult, assert_output_idle,
    lifecycle, patient_options, progress_after_loading, queue, wait_for, wait_until,
};

const SOON: Duration = Duration::from_millis(50);
const LONGER_THAN_THE_TEST: Duration = Duration::from_secs(60);

struct Paused {
    engine: Engine,
    events: mpsc::Receiver<PlaybackEvent>,
    device: FakeDevice,
}

fn paused(
    output_idle_delay: Duration,
    refused: &[Rest],
) -> Result<Paused, Box<dyn std::error::Error>> {
    let song = track("song")?;
    let (output, device) = FakeOutput::ramp(Pace::Realtime)?;
    let mut output = Some(output.refusing(refused));
    let (source, _) = FakeSource::new(&[(&song, Clip::Ramp(LONG_CLIP))], Offsets::Ignored);
    let options = patient_options();
    let (engine, events) = Engine::spawn_with(
        move |_| output.take().ok_or(OutputError::NoDevice),
        source,
        Arc::new(Codecs::default()),
        EngineOptions {
            timing: StreamTiming {
                output_idle_delay,
                ..options.timing
            },
            ..options
        },
    )?;
    engine.send(Command::Play(queue(&[&song])?))?;
    wait_for(&events, &PLAYING)?;
    engine.send(Command::Seek(SEEK_TARGET))?;
    wait_for(&events, &PLAYING)?;
    engine.send(Command::Pause)?;
    wait_for(&events, &PAUSED)?;
    Ok(Paused {
        engine,
        events,
        device,
    })
}

#[test]
fn a_long_pause_suspends_the_output_and_resuming_plays_on_from_there() -> TestResult {
    let paused = paused(SOON, &[])?;
    wait_until(|| paused.device.rests() == [Rest::Suspended])?;
    assert_output_idle(&paused.device);
    let heard = paused.device.consumed_samples();

    paused.engine.send(Command::Resume)?;

    let seen = wait_for(&paused.events, &PLAYING)?;
    assert_eq!(lifecycle(&seen), [PLAYING]);
    wait_until(|| paused.device.consumed_samples() > heard)?;
    assert_eq!(paused.device.rests(), [Rest::Suspended, Rest::Resumed]);
    Ok(())
}

#[test]
fn a_short_pause_keeps_the_output_running() -> TestResult {
    let paused = paused(LONGER_THAN_THE_TEST, &[])?;
    thread::sleep(SETTLE);

    paused.engine.send(Command::Resume)?;

    wait_for(&paused.events, &PLAYING)?;
    assert_eq!(paused.device.rests(), []);
    Ok(())
}

#[test]
fn an_output_that_cannot_be_suspended_still_resumes() -> TestResult {
    let paused = paused(SOON, &[Rest::Suspended])?;
    wait_until(|| paused.device.rests() == [Rest::Suspended])?;
    thread::sleep(SETTLE);
    let heard = paused.device.consumed_samples();

    paused.engine.send(Command::Resume)?;

    wait_for(&paused.events, &PLAYING)?;
    wait_until(|| paused.device.consumed_samples() > heard)?;
    assert_eq!(paused.device.rests(), [Rest::Suspended]);
    Ok(())
}

#[test]
fn an_output_that_cannot_wake_up_is_started_again_at_the_same_position() -> TestResult {
    let paused = paused(SOON, &[Rest::Resumed])?;
    wait_until(|| paused.device.rests() == [Rest::Suspended])?;
    let heard = paused.device.consumed_samples();

    paused.engine.send(Command::Resume)?;

    wait_for(&paused.events, &LOADING)?;
    let mut seen = vec![LOADING];
    seen.extend(wait_for(&paused.events, &PLAYING)?);
    let resumed_at = progress_after_loading(&seen).ok_or("no progress after waking up")?;
    assert!(resumed_at >= SEEK_TARGET, "resumed at {resumed_at:?}");
    wait_until(|| paused.device.consumed_samples() > heard)?;
    Ok(())
}

#[test]
fn a_suspended_output_still_answers_right_away() -> TestResult {
    let paused = paused(SOON, &[])?;
    wait_until(|| paused.device.rests() == [Rest::Suspended])?;
    thread::sleep(SETTLE);
    let heard = paused.device.consumed_samples();
    let asked = Instant::now();

    paused.engine.send(Command::Resume)?;
    wait_until(|| paused.device.consumed_samples() > heard)?;

    assert!(asked.elapsed() < SETTLE, "took {:?}", asked.elapsed());
    Ok(())
}
