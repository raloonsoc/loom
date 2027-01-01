use std::{mem, time::Duration};

use cpal::{FromSample, Sample};
use loom_domain::FadeLevels;
use ringbuf::{
    HeapCons, HeapProd, HeapRb,
    traits::{Consumer, Producer, Split},
};

use super::{
    Gate,
    ring::{Lane, audible},
};

const MOST_LANES: usize = 6;
const LARGEST_SHARE_OF_A_SONG: usize = 3;

pub(crate) struct Handover {
    pub(crate) lane: Lane,
    pub(crate) overlap_frames: usize,
}

impl Handover {
    fn overlap(&self) -> usize {
        if self.lane.transport().is_complete() {
            self.overlap_frames
                .min(self.lane.frames() / LARGEST_SHARE_OF_A_SONG)
        } else {
            self.overlap_frames
        }
    }

    fn can_start(&self) -> bool {
        let transport = self.lane.transport();
        transport.gate() == Gate::Open && (self.lane.frames() > 0 || transport.is_complete())
    }
}

pub(crate) struct Relay {
    handovers: HeapProd<Handover>,
    retired: HeapCons<Lane>,
    lanes: usize,
}

impl Relay {
    #[must_use]
    pub(crate) fn send(&mut self, handover: Handover) -> bool {
        self.drop_retired();
        if self.lanes >= MOST_LANES || self.handovers.try_push(handover).is_err() {
            return false;
        }
        self.lanes += 1;
        true
    }

    pub(crate) fn drop_retired(&mut self) {
        while self.retired.try_pop().is_some() {
            self.lanes = self.lanes.saturating_sub(1);
        }
    }
}

struct Leaving {
    lane: Lane,
    frames: usize,
    faded: usize,
}

impl Leaving {
    fn is_gone(&self) -> bool {
        self.faded >= self.frames
    }

    fn levels(&self) -> FadeLevels {
        let frames = |count: usize| Duration::from_nanos(u64::try_from(count).unwrap_or(u64::MAX));
        FadeLevels::at(frames(self.faded).div_duration_f32(frames(self.frames)))
    }
}

pub struct SampleConsumer {
    lead: Lane,
    leaving: Option<Leaving>,
    next: Option<Handover>,
    handovers: HeapCons<Handover>,
    retired: HeapProd<Lane>,
}

impl SampleConsumer {
    pub(crate) fn starting_with(lead: Lane) -> (Self, Relay) {
        let (handovers, incoming) = HeapRb::new(MOST_LANES).split();
        let (retired, outgoing) = HeapRb::new(MOST_LANES).split();
        (
            Self {
                lead,
                leaving: None,
                next: None,
                handovers: incoming,
                retired,
            },
            Relay {
                handovers,
                retired: outgoing,
                lanes: 1,
            },
        )
    }

    pub fn fill<T: Sample + FromSample<f32>>(&mut self, output: &mut [T]) -> usize {
        self.receive_next();
        let written = match self.lead.transport().gate() {
            Gate::Open => self.play_into(output),
            Gate::Closed => {
                self.lead.transport().set_starved(false);
                0
            }
        };
        for slot in output.iter_mut().skip(written) {
            *slot = T::EQUILIBRIUM;
        }
        if self.lead.is_exhausted() {
            self.lead.transport().mark_drained();
        }
        written
    }

    #[must_use]
    pub fn is_exhausted(&self) -> bool {
        self.lead.is_exhausted()
    }

    fn receive_next(&mut self) {
        while let Some(handover) = self.handovers.try_pop() {
            if let Some(replaced) = self.next.replace(handover) {
                self.retire(replaced.lane);
            }
        }
        if let Some(withdrawn) = self
            .next
            .take_if(|next| next.lane.transport().is_withdrawn())
        {
            self.retire(withdrawn.lane);
        }
    }

    fn play_into<T: Sample + FromSample<f32>>(&mut self, output: &mut [T]) -> usize {
        let mut written = 0;
        let mut from_lead = 0;
        while let Some(room) = output.get_mut(written..).filter(|room| !room.is_empty()) {
            if self.start_next_when_due() {
                from_lead = 0;
            }
            let (samples, lead_samples) = if let Some(leaving) = self.leaving.as_mut() {
                mix(leaving, &mut self.lead, room)
            } else {
                let until_next = self.samples_until_next().min(room.len());
                let samples = room
                    .get_mut(..until_next)
                    .map_or(0, |room| self.lead.pop_into(room));
                (samples, samples)
            };
            if samples == 0 {
                break;
            }
            written += samples;
            from_lead += lead_samples;
            if let Some(gone) = self.leaving.take_if(|leaving| leaving.is_gone()) {
                self.retire(gone.lane);
            }
        }
        if !output.is_empty() {
            let starved = from_lead == 0 && self.lead.is_fed();
            self.lead.transport().set_starved(starved);
        }
        written
    }

    fn samples_until_next(&self) -> usize {
        self.next
            .as_ref()
            .filter(|next| self.can_follow(next))
            .map_or(usize::MAX, |next| {
                self.lead
                    .samples_in(self.lead.frames().saturating_sub(next.overlap()))
            })
    }

    fn can_follow(&self, next: &Handover) -> bool {
        self.lead.transport().is_complete() && next.can_start()
    }

    fn start_next_when_due(&mut self) -> bool {
        let remaining = self.lead.frames();
        let due = self
            .next
            .as_ref()
            .is_some_and(|next| self.can_follow(next) && remaining <= next.overlap());
        if !due {
            return false;
        }
        let Some(next) = self.next.take() else {
            return false;
        };
        if !next.lane.transport().claim() {
            self.retire(next.lane);
            return false;
        }
        let lane = mem::replace(&mut self.lead, next.lane);
        let leaving = Leaving {
            lane,
            frames: remaining,
            faded: 0,
        };
        let gone = if leaving.is_gone() {
            Some(leaving)
        } else {
            self.leaving.replace(leaving)
        };
        if let Some(gone) = gone {
            self.retire(gone.lane);
        }
        true
    }

    fn retire(&mut self, lane: Lane) {
        lane.transport().mark_drained();
        drop(self.retired.try_push(lane));
    }
}

fn mix<T: Sample + FromSample<f32>>(
    leaving: &mut Leaving,
    entering: &mut Lane,
    output: &mut [T],
) -> (usize, usize) {
    let channels = entering.channels();
    let frames = (output.len() / channels).min(leaving.frames - leaving.faded);
    let entered = entering.frames().min(frames);
    let leaving_gain = leaving.lane.transport().gain();
    let entering_gain = entering.transport().gain();
    for (index, frame) in output.chunks_exact_mut(channels).take(frames).enumerate() {
        let levels = leaving.levels();
        for slot in frame {
            let old = leaving.lane.next_sample() * leaving_gain * levels.leaving;
            let new = if index < entered {
                entering.next_sample() * entering_gain * levels.entering
            } else {
                0.0
            };
            *slot = audible(old + new);
        }
        leaving.faded += 1;
    }
    leaving.lane.record_played(frames);
    entering.record_played(entered);
    (frames * channels, entered * channels)
}

#[cfg(test)]
#[path = "mixer/tests.rs"]
mod tests;
