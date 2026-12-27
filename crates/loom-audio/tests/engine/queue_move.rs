use std::time::Duration;

use loom_audio::Command;
use loom_domain::{QueueMove, Track};

use super::fakes::{Clip, FakeOutput, FakeSource, Offsets, Pace, track};
use super::{PLAYING, TestResult, lifecycle, queue, queue_changed, spawn, started, wait_for};

const ENDING_CLIP: Duration = Duration::from_secs(2);

fn to_first_place(track: &Track, played: usize) -> Command {
    Command::MoveUpcoming(QueueMove {
        track: track.id.clone(),
        played,
        from: 1,
        to: 0,
    })
}

#[test]
fn a_track_moved_to_the_first_place_plays_when_the_current_one_ends() -> TestResult {
    let tracks = [track("one")?, track("two")?, track("three")?];
    let (output, _device) = FakeOutput::ramp(Pace::Realtime)?;
    let clips: Vec<(&Track, Clip)> = tracks
        .iter()
        .map(|track| (track, Clip::Ramp(ENDING_CLIP)))
        .collect();
    let (source, _) = FakeSource::new(&clips, Offsets::Ignored);
    let (engine, events) = spawn(output, source)?;
    let [one, two, three] = &tracks;
    engine.send(Command::Play(queue(&[one, two, three])?))?;
    wait_for(&events, &PLAYING)?;

    engine.send(to_first_place(three, 0))?;

    let seen = wait_for(&events, &queue_changed(one, &[], &[three, two]))?;
    assert_eq!(
        lifecycle(&seen),
        Vec::new(),
        "the current track keeps playing"
    );
    let seen = wait_for(&events, &started(three))?;
    assert!(!seen.contains(&started(two)));
    wait_for(&events, &started(two))?;
    Ok(())
}

#[test]
fn a_stale_move_leaves_the_queue_as_it_was() -> TestResult {
    let tracks = [track("one")?, track("two")?, track("three")?];
    let (output, _device) = FakeOutput::ramp(Pace::Realtime)?;
    let clips: Vec<(&Track, Clip)> = tracks
        .iter()
        .map(|track| (track, Clip::Ramp(ENDING_CLIP)))
        .collect();
    let (source, _) = FakeSource::new(&clips, Offsets::Ignored);
    let (engine, events) = spawn(output, source)?;
    let [one, two, three] = &tracks;
    engine.send(Command::Play(queue(&[one, two, three])?))?;
    wait_for(&events, &PLAYING)?;

    engine.send(to_first_place(three, 1))?;

    let seen = wait_for(&events, &started(two))?;
    assert!(!seen.contains(&queue_changed(one, &[], &[three, two])));
    Ok(())
}
