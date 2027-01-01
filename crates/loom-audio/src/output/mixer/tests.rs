use std::{
    num::{NonZeroU16, NonZeroU32},
    sync::Arc,
    time::Duration,
};

use super::{Handover, Relay, SampleConsumer};
use crate::{
    AudioFormat, ChannelCount, SampleRate,
    output::{Delivery, Gate, SampleProducer, Transport, sample_ring},
};

const FORMAT: AudioFormat = AudioFormat {
    sample_rate: SampleRate(NonZeroU32::new(1_000).unwrap()),
    channels: ChannelCount(NonZeroU16::new(1).unwrap()),
};
const RING: Duration = Duration::from_millis(100);
const TOLERANCE: f32 = 0.000_1;
const OLD: f32 = 0.5;
const NEW: f32 = 0.25;
const LONG_ENOUGH_TO_OVERLAP: usize = 3;
const REPLACEMENTS: usize = 20;

struct Songs {
    consumer: SampleConsumer,
    relay: Relay,
    old: Arc<Transport>,
    new: Arc<Transport>,
}

fn filled(frames: usize, level: f32) -> (SampleProducer, super::Lane, Arc<Transport>) {
    let (mut producer, lane, transport) = sample_ring(FORMAT, RING);
    transport.set_gate(Gate::Open);
    assert_eq!(producer.push_all(&vec![level; frames]), Delivery::Delivered);
    (producer, lane, transport)
}

fn ended(frames: usize, level: f32) -> (super::Lane, Arc<Transport>) {
    let (producer, lane, transport) = filled(frames, level);
    producer.mark_complete();
    (lane, transport)
}

fn songs(frames: usize, overlap_frames: usize) -> Songs {
    let (old_lane, old) = ended(frames, OLD);
    let (new_lane, new) = ended(frames * LONG_ENOUGH_TO_OVERLAP, NEW);
    let (consumer, mut relay) = SampleConsumer::starting_with(old_lane);
    assert!(relay.send(Handover {
        lane: new_lane,
        overlap_frames,
    }));
    Songs {
        consumer,
        relay,
        old,
        new,
    }
}

fn near(heard: f32, expected: f32) -> bool {
    (heard - expected).abs() < TOLERANCE
}

#[test]
fn the_next_song_starts_right_after_the_last_sound() {
    let mut songs = songs(6, 0);
    let mut output = [0.0_f32; 10];

    assert_eq!(songs.consumer.fill(&mut output), 10);

    assert_eq!(output[..6], [OLD; 6]);
    assert_eq!(output[6..], [NEW; 4]);
    assert!(songs.old.is_drained());
    assert!(songs.new.is_sounding());
    assert_eq!(songs.new.frames_played(), 4);
}

#[test]
fn two_songs_overlap_without_a_dip() {
    let mut songs = songs(20, 10);
    let mut output = [0.0_f32; 30];

    assert_eq!(songs.consumer.fill(&mut output), 30);

    assert_eq!(output[..10], [OLD; 10]);
    assert!(near(output[10], OLD));
    let halfway = (OLD + NEW) * std::f32::consts::FRAC_1_SQRT_2;
    assert!(near(output[15], halfway), "{}", output[15]);
    assert_eq!(output[20..], [NEW; 10]);
    assert_eq!(songs.old.frames_played(), 20);
    assert_eq!(songs.new.frames_played(), 20);
}

#[test]
fn an_overlap_is_the_same_whatever_the_size_of_each_request() {
    let mut whole = [0.0_f32; 30];
    songs(20, 10).consumer.fill(&mut whole);
    for size in [1, 3, 7] {
        let mut songs = songs(20, 10);
        let mut heard = Vec::new();
        while heard.len() < whole.len() {
            let mut part = vec![0.0_f32; size.min(whole.len() - heard.len())];
            assert_eq!(songs.consumer.fill(&mut part), part.len());
            heard.extend(part);
        }
        assert_eq!(heard, whole, "asking for {size} at a time");
    }
}

#[test]
fn each_song_keeps_its_own_loudness_during_the_overlap() {
    let mut songs = songs(20, 10);
    songs.old.set_normalization(0.5);
    let mut output = [0.0_f32; 30];

    songs.consumer.fill(&mut output);

    assert!(near(output[9], OLD * 0.5));
    assert!(near(output[10], OLD * 0.5));
    assert!(near(output[29], NEW));
}

#[test]
fn a_pause_halfway_silences_both_and_resumes_both() {
    let mut songs = songs(20, 10);
    let mut before = [0.0_f32; 15];
    songs.consumer.fill(&mut before);
    for song in [&songs.old, &songs.new] {
        song.set_gate(Gate::Closed);
    }

    let mut paused = [1.0_f32; 8];
    assert_eq!(songs.consumer.fill(&mut paused), 0);
    assert_eq!(paused, [0.0; 8]);

    songs.new.set_gate(Gate::Open);
    let mut after = [0.0_f32; 1];
    songs.consumer.fill(&mut after);
    let halfway = (OLD + NEW) * std::f32::consts::FRAC_1_SQRT_2;
    assert!(near(after[0], halfway), "{}", after[0]);
}

#[test]
fn a_song_that_has_not_ended_is_not_overlapped() {
    let (mut producer, lane, _) = filled(5, OLD);
    let (new_lane, new) = ended(5, NEW);
    let (mut consumer, mut relay) = SampleConsumer::starting_with(lane);
    assert!(relay.send(Handover {
        lane: new_lane,
        overlap_frames: 10,
    }));

    assert_eq!(consumer.fill(&mut [0.0_f32; 8]), 5);

    assert!(!new.is_sounding());
    assert_eq!(producer.push_all(&[OLD; 2]), Delivery::Delivered);
    drop(producer);
    assert_eq!(consumer.fill(&mut [0.0_f32; 8]), 2);
    assert!(!new.is_sounding(), "the song was cut, it did not end");
}

#[test]
fn a_withdrawn_song_never_sounds_and_stops_its_decoder() {
    let (old_lane, _) = ended(4, OLD);
    let (producer, new_lane, new) = filled(4, NEW);
    let (mut consumer, mut relay) = SampleConsumer::starting_with(old_lane);
    assert!(relay.send(Handover {
        lane: new_lane,
        overlap_frames: 0,
    }));

    assert!(new.withdraw());

    assert!(producer.is_abandoned());
    assert_eq!(consumer.fill(&mut [0.0_f32; 8]), 4);
    assert!(!new.is_sounding());
    relay.drop_retired();
}

#[test]
fn a_song_that_sounds_cannot_be_withdrawn() {
    let mut songs = songs(4, 0);
    songs.consumer.fill(&mut [0.0_f32; 6]);

    assert!(!songs.new.withdraw());
    songs.relay.drop_retired();
}

#[test]
fn the_last_handover_wins() {
    let mut songs = songs(4, 0);
    let (lane, newest) = ended(4, 1.0);
    assert!(songs.new.withdraw());
    assert!(songs.relay.send(Handover {
        lane,
        overlap_frames: 0,
    }));
    let mut output = [0.0_f32; 6];

    songs.consumer.fill(&mut output);

    assert_eq!(output[4..], [1.0; 2]);
    assert!(newest.is_sounding());
}

#[test]
fn a_next_song_that_is_late_starts_when_it_arrives() {
    let (old_lane, old) = ended(4, OLD);
    let (mut producer, new_lane, new) = filled(0, NEW);
    let (mut consumer, mut relay) = SampleConsumer::starting_with(old_lane);
    assert!(relay.send(Handover {
        lane: new_lane,
        overlap_frames: 2,
    }));

    assert_eq!(consumer.fill(&mut [0.0_f32; 6]), 4);
    assert!(old.is_drained());
    assert!(!new.is_sounding());

    assert_eq!(producer.push_all(&[NEW; 3]), Delivery::Delivered);
    let mut output = [0.0_f32; 3];
    assert_eq!(consumer.fill(&mut output), 3);
    assert_eq!(output, [NEW; 3]);
    assert!(new.is_sounding());
}

#[test]
fn a_late_song_waits_while_it_is_paused() {
    let (old_lane, _) = ended(4, OLD);
    let (mut producer, new_lane, new) = filled(0, NEW);
    let (mut consumer, mut relay) = SampleConsumer::starting_with(old_lane);
    assert!(relay.send(Handover {
        lane: new_lane,
        overlap_frames: 0,
    }));
    assert_eq!(consumer.fill(&mut [0.0_f32; 6]), 4);
    new.set_gate(Gate::Closed);
    assert_eq!(producer.push_all(&[NEW; 8]), Delivery::Delivered);

    let mut paused = [1.0_f32; 4];
    assert_eq!(consumer.fill(&mut paused), 0);
    assert_eq!(paused, [0.0; 4]);

    new.set_gate(Gate::Open);
    let mut resumed = [0.0_f32; 4];
    assert_eq!(consumer.fill(&mut resumed), 4);
    assert_eq!(resumed, [NEW; 4]);
}

#[test]
fn a_next_song_without_any_sound_ends_at_once() {
    let (old_lane, old) = ended(4, OLD);
    let (new_lane, new) = ended(0, NEW);
    let (mut consumer, mut relay) = SampleConsumer::starting_with(old_lane);
    assert!(relay.send(Handover {
        lane: new_lane,
        overlap_frames: 2,
    }));
    let mut output = [1.0_f32; 6];

    assert_eq!(consumer.fill(&mut output), 4);

    assert_eq!(output, [OLD, OLD, OLD, OLD, 0.0, 0.0]);
    assert!(old.is_drained());
    assert!(new.is_sounding());
    assert!(new.is_drained());
}

#[test]
fn a_short_next_song_overlaps_no_more_than_a_third_of_it() {
    let (old_lane, _) = ended(20, OLD);
    let (new_lane, _) = ended(6, NEW);
    let (mut consumer, mut relay) = SampleConsumer::starting_with(old_lane);
    assert!(relay.send(Handover {
        lane: new_lane,
        overlap_frames: 10,
    }));
    let mut output = [0.0_f32; 24];

    assert_eq!(consumer.fill(&mut output), 24);

    assert_eq!(output[..18], [OLD; 18]);
    assert_eq!(output[20..], [NEW; 4]);
}

#[test]
fn songs_are_never_freed_while_filling_the_output() {
    let (old_lane, _) = ended(4, OLD);
    let (mut consumer, mut relay) = SampleConsumer::starting_with(old_lane);
    let mut replaced = Vec::new();
    for round in 0..REPLACEMENTS {
        let (lane, transport) = ended(4, NEW);
        if relay.send(Handover {
            lane,
            overlap_frames: 0,
        }) {
            replaced.push(transport);
        }
        if round == 0 {
            consumer.fill(&mut [0.0_f32; 1]);
        }
    }
    assert!(replaced.iter().all(|transport| transport.withdraw()));
    let held = |songs: &[Arc<Transport>]| songs.iter().map(Arc::strong_count).sum::<usize>();
    let before = held(&replaced);
    assert!(before > replaced.len() + 1);

    consumer.fill(&mut [0.0_f32; 1]);

    assert_eq!(held(&replaced), before);
    relay.drop_retired();
    assert_eq!(held(&replaced), replaced.len());
    let (lane, _) = ended(4, NEW);
    assert!(relay.send(Handover {
        lane,
        overlap_frames: 0,
    }));
}
