use std::time::Duration;

use loom_audio::{Command, Rendition};
use loom_domain::{AudioCodec, PlaybackEvent, PlaybackState, TrackFailure, TrackFormat};

use super::{
    LOADING, LONG_CLIP, PAUSED, PLAYING, SEEK_TARGET, STOPPED, TestResult, assert_near, failed,
    fakes::{Clip, FakeOutput, FakeSource, Offsets, Opened, Pace, track},
    lifecycle, progress_after_loading, queue, spawn, started, wait_for,
};

fn attempts(opens: &[Opened]) -> Vec<(Duration, Rendition)> {
    opens
        .iter()
        .map(|opened| (opened.position, opened.rendition))
        .collect()
}

#[test]
fn an_undecodable_track_is_reopened_converted_once_at_the_same_position() -> TestResult {
    let song = track("atmos")?;
    let (output, _device) = FakeOutput::ramp(Pace::Realtime)?;
    let (source, opens) = FakeSource::new(
        &[(&song, Clip::DolbyUnlessConverted(LONG_CLIP))],
        Offsets::Ignored,
    );
    let (engine, events) = spawn(output, source)?;

    engine.send(Command::Cue {
        queue: queue(&[&song])?,
        position: SEEK_TARGET,
    })?;

    let seen = wait_for(&events, &PAUSED)?;
    assert_eq!(lifecycle(&seen), [LOADING, started(&song), PAUSED]);
    assert_near(
        progress_after_loading(&seen).ok_or("no progress after cueing")?,
        SEEK_TARGET,
    );
    assert!(seen.iter().any(|event| matches!(
        event,
        PlaybackEvent::StreamFormat { format, .. } if format.codec == Some(AudioCodec::Pcm)
    )));
    assert_eq!(
        attempts(&opens.try_iter().collect::<Vec<_>>()),
        [
            (SEEK_TARGET, Rendition::Preferred),
            (SEEK_TARGET, Rendition::Compatible),
        ]
    );
    Ok(())
}

#[test]
fn a_converted_track_that_still_cannot_be_decoded_fails_as_undecodable() -> TestResult {
    let song = track("atmos")?;
    let (output, _device) = FakeOutput::ramp(Pace::Fast)?;
    let (source, opens) = FakeSource::new(&[(&song, Clip::Dolby)], Offsets::Ignored);
    let (engine, events) = spawn(output, source)?;

    engine.send(Command::Play(queue(&[&song])?))?;

    let seen = wait_for(&events, &STOPPED)?;
    assert_eq!(
        lifecycle(&seen),
        [
            LOADING,
            failed(&song, TrackFailure::Undecodable),
            PlaybackEvent::QueueFinished,
            STOPPED,
        ]
    );
    assert_eq!(
        attempts(&opens.try_iter().collect::<Vec<_>>()),
        [
            (Duration::ZERO, Rendition::Preferred),
            (Duration::ZERO, Rendition::Compatible),
        ]
    );
    Ok(())
}

#[test]
fn a_dolby_file_is_not_asked_for_twice_when_it_cannot_be_decoded() -> TestResult {
    let mut song = track("atmos")?;
    song.format = TrackFormat {
        suffix: Some("eac3".to_owned()),
        ..TrackFormat::default()
    };
    let (output, _device) = FakeOutput::ramp(Pace::Fast)?;
    let (source, opens) = FakeSource::new(&[(&song, Clip::Dolby)], Offsets::Ignored);
    let (engine, events) = spawn(output, source)?;

    engine.send(Command::Play(queue(&[&song])?))?;

    let seen = wait_for(&events, &STOPPED)?;
    assert!(seen.contains(&failed(&song, TrackFailure::Undecodable)));
    assert_eq!(opens.try_iter().count(), 1);
    Ok(())
}

#[test]
fn seeking_after_falling_back_keeps_the_converted_version() -> TestResult {
    let song = track("atmos")?;
    let (output, _device) = FakeOutput::ramp(Pace::Realtime)?;
    let (source, opens) = FakeSource::new(
        &[(&song, Clip::DolbyUnlessConverted(LONG_CLIP))],
        Offsets::Honored,
    );
    let (engine, events) = spawn(output, source)?;

    engine.send(Command::Play(queue(&[&song])?))?;
    wait_for(&events, &PLAYING)?;
    engine.send(Command::Seek(SEEK_TARGET))?;
    wait_for(
        &events,
        &PlaybackEvent::StateChanged(PlaybackState::Loading),
    )?;
    wait_for(&events, &PLAYING)?;

    assert_eq!(
        attempts(&opens.try_iter().collect::<Vec<_>>()),
        [
            (Duration::ZERO, Rendition::Preferred),
            (Duration::ZERO, Rendition::Compatible),
            (SEEK_TARGET, Rendition::Compatible),
        ]
    );
    Ok(())
}
