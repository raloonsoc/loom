use loom_audio::Command;
use loom_domain::{QueuePlacement, Track};

use super::fakes::{Clip, FakeOutput, FakeSource, Offsets, Pace, track};
use super::{
    LONG_CLIP, PLAYING, TestResult, lifecycle, queue, queue_changed, spawn, started, wait_for,
};

#[test]
fn play_next_queues_a_track_after_the_current_one_without_restarting_it() -> TestResult {
    let tracks = [track("one")?, track("two")?, track("three")?];
    let (output, _device) = FakeOutput::ramp(Pace::Realtime)?;
    let clips: Vec<(&Track, Clip)> = tracks
        .iter()
        .map(|track| (track, Clip::Ramp(LONG_CLIP)))
        .collect();
    let (source, _) = FakeSource::new(&clips, Offsets::Ignored);
    let (engine, events) = spawn(output, source)?;
    let [one, two, three] = &tracks;
    engine.send(Command::Play(queue(&[one, two])?))?;
    wait_for(&events, &PLAYING)?;

    engine.send(Command::Insert {
        tracks: vec![three.clone()],
        placement: QueuePlacement::Next,
    })?;

    let seen = wait_for(&events, &queue_changed(one, &[], &[three, two]))?;
    assert_eq!(
        lifecycle(&seen),
        Vec::new(),
        "the current track keeps playing"
    );
    engine.send(Command::Next)?;
    wait_for(&events, &started(three))?;
    Ok(())
}

#[test]
fn add_to_queue_plays_the_track_before_the_rest_of_the_queue() -> TestResult {
    let tracks = [track("one")?, track("two")?, track("three")?];
    let (output, _device) = FakeOutput::ramp(Pace::Realtime)?;
    let clips: Vec<(&Track, Clip)> = tracks
        .iter()
        .map(|track| (track, Clip::Ramp(LONG_CLIP)))
        .collect();
    let (source, _) = FakeSource::new(&clips, Offsets::Ignored);
    let (engine, events) = spawn(output, source)?;
    let [one, two, three] = &tracks;
    engine.send(Command::Play(queue(&[one, two])?))?;
    wait_for(&events, &PLAYING)?;

    engine.send(Command::Insert {
        tracks: vec![three.clone()],
        placement: QueuePlacement::Last,
    })?;

    wait_for(&events, &queue_changed(one, &[], &[three, two]))?;
    Ok(())
}
