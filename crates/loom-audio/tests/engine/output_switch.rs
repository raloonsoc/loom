use std::{
    collections::VecDeque,
    sync::{Arc, mpsc},
    thread,
};

use loom_audio::{Codecs, Command, Engine, OutputError};
use loom_domain::{OutputDeviceId, PlaybackEvent};

use super::fakes::{Clip, FakeDevice, FakeOutput, FakeSource, Offsets, Pace, track};
use super::{
    EVENT_TIMEOUT, LOADING, LONG_CLIP, PAUSED, PLAYING, SAMPLE_TOLERANCE, SEEK_TARGET, SETTLE,
    TestResult, assert_near, assert_output_idle, lifecycle, patient_timing, progress_after_loading,
    queue, ramp_sample_at, wait_for, wait_until,
};

const HEADPHONES: &str = "fake:headphones";

struct Switchable {
    engine: Engine,
    events: mpsc::Receiver<PlaybackEvent>,
    requested: mpsc::Receiver<Option<OutputDeviceId>>,
    first: FakeDevice,
    second: FakeDevice,
}

fn spawn_switchable(second_opens: bool) -> Result<Switchable, Box<dyn std::error::Error>> {
    let song = track("song")?;
    let (first_output, first) = FakeOutput::ramp(Pace::Realtime)?;
    let (second_output, second) = FakeOutput::ramp(Pace::Realtime)?;
    let mut outputs = VecDeque::from([Ok(first_output)]);
    outputs.push_back(if second_opens {
        Ok(second_output)
    } else {
        Err(OutputError::NoDevice)
    });
    let (request, requested) = mpsc::channel();
    let (source, _) = FakeSource::new(&[(&song, Clip::Ramp(LONG_CLIP))], Offsets::Ignored);
    let (engine, events) = Engine::spawn_with_timing(
        move |device: Option<&OutputDeviceId>| {
            request
                .send(device.cloned())
                .map_err(|_| OutputError::NoDevice)?;
            outputs.pop_front().unwrap_or(Err(OutputError::NoDevice))
        },
        source,
        Arc::new(Codecs::default()),
        patient_timing(),
    )?;
    requested.recv_timeout(EVENT_TIMEOUT)?;
    engine.send(Command::Play(queue(&[&song])?))?;
    wait_for(&events, &PLAYING)?;
    engine.send(Command::Seek(SEEK_TARGET))?;
    wait_for(&events, &PLAYING)?;
    Ok(Switchable {
        engine,
        events,
        requested,
        first,
        second,
    })
}

fn headphones() -> Result<OutputDeviceId, Box<dyn std::error::Error>> {
    Ok(OutputDeviceId::try_from(HEADPHONES)?)
}

#[test]
fn switching_output_resumes_the_track_on_the_new_device_at_the_same_position() -> TestResult {
    let switchable = spawn_switchable(true)?;

    switchable
        .engine
        .send(Command::SetOutputDevice(Some(headphones()?)))?;

    assert_eq!(
        switchable.requested.recv_timeout(EVENT_TIMEOUT)?,
        Some(headphones()?)
    );
    let seen = wait_for(&switchable.events, &PLAYING)?;
    assert_eq!(lifecycle(&seen), [LOADING, PLAYING]);
    let resumed_at = progress_after_loading(&seen).ok_or("no progress after switching")?;
    assert!(resumed_at >= SEEK_TARGET, "resumed at {resumed_at:?}");
    let first_sample = switchable
        .second
        .first_samples
        .recv_timeout(EVENT_TIMEOUT)?;
    assert!(
        (first_sample - ramp_sample_at(resumed_at)).abs() <= SAMPLE_TOLERANCE,
        "first sample on the new device was {first_sample}"
    );
    assert_output_idle(&switchable.first);
    Ok(())
}

#[test]
fn switching_output_while_paused_stays_paused() -> TestResult {
    let switchable = spawn_switchable(true)?;
    switchable.engine.send(Command::Pause)?;
    wait_for(&switchable.events, &PAUSED)?;
    switchable.engine.send(Command::Seek(SEEK_TARGET))?;
    wait_for(&switchable.events, &PAUSED)?;

    switchable
        .engine
        .send(Command::SetOutputDevice(Some(headphones()?)))?;

    let seen = wait_for(&switchable.events, &PAUSED)?;
    assert_eq!(lifecycle(&seen), [LOADING, PAUSED]);
    assert_near(
        progress_after_loading(&seen).ok_or("no progress after switching")?,
        SEEK_TARGET,
    );
    assert_output_idle(&switchable.second);
    Ok(())
}

#[test]
fn a_device_that_fails_to_open_keeps_playing_on_the_current_one() -> TestResult {
    let switchable = spawn_switchable(false)?;

    switchable
        .engine
        .send(Command::SetOutputDevice(Some(headphones()?)))?;

    switchable.requested.recv_timeout(EVENT_TIMEOUT)?;
    thread::sleep(SETTLE);
    assert_eq!(
        lifecycle(&switchable.events.try_iter().collect::<Vec<_>>()),
        []
    );
    let consumed = switchable.first.consumed_samples();
    wait_until(|| switchable.first.consumed_samples() > consumed)?;
    Ok(())
}
