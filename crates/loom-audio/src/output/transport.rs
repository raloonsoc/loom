use std::{
    sync::{
        OnceLock,
        atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, AtomicUsize, Ordering},
    },
    thread::{self, Thread},
};

use loom_domain::Volume;

const UNITY: f32 = 1.0;
const WAITING: u8 = 0;
const SOUNDING: u8 = 1;
const WITHDRAWN: u8 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Gate {
    Open,
    Closed,
}

#[derive(Debug)]
pub(crate) struct Transport {
    open: AtomicBool,
    frames_played: AtomicU64,
    buffered_samples: AtomicUsize,
    starved: AtomicBool,
    producer_finished: AtomicBool,
    complete: AtomicBool,
    turn: AtomicU8,
    drained: AtomicBool,
    gain: AtomicU32,
    normalization: AtomicU32,
    waiting_producer: OnceLock<Thread>,
}

impl Default for Transport {
    fn default() -> Self {
        Self {
            open: AtomicBool::default(),
            frames_played: AtomicU64::default(),
            buffered_samples: AtomicUsize::default(),
            starved: AtomicBool::default(),
            producer_finished: AtomicBool::default(),
            complete: AtomicBool::default(),
            turn: AtomicU8::new(WAITING),
            drained: AtomicBool::default(),
            gain: AtomicU32::new(Volume::FULL.gain().to_bits()),
            normalization: AtomicU32::new(UNITY.to_bits()),
            waiting_producer: OnceLock::new(),
        }
    }
}

impl Transport {
    pub(crate) fn set_volume(&self, volume: Volume) {
        self.gain.store(volume.gain().to_bits(), Ordering::Relaxed);
    }

    pub(crate) fn set_normalization(&self, amplitude: f32) {
        self.normalization
            .store(amplitude.to_bits(), Ordering::Relaxed);
    }

    pub(super) fn gain(&self) -> f32 {
        f32::from_bits(self.gain.load(Ordering::Relaxed))
            * f32::from_bits(self.normalization.load(Ordering::Relaxed))
    }

    pub(crate) fn set_gate(&self, gate: Gate) {
        self.open.store(gate == Gate::Open, Ordering::Release);
        match gate {
            Gate::Open => {
                if let Some(producer) = self.waiting_producer.get() {
                    producer.unpark();
                }
            }
            Gate::Closed => self.starved.store(false, Ordering::Relaxed),
        }
    }

    pub(super) fn set_waiting_producer(&self) {
        self.waiting_producer.get_or_init(thread::current);
    }

    pub(crate) fn gate(&self) -> Gate {
        if self.open.load(Ordering::Acquire) {
            Gate::Open
        } else {
            Gate::Closed
        }
    }

    pub(crate) fn frames_played(&self) -> u64 {
        self.frames_played.load(Ordering::Relaxed)
    }

    pub(crate) fn buffered_samples(&self) -> usize {
        self.buffered_samples.load(Ordering::Relaxed)
    }

    pub(crate) fn is_starved(&self) -> bool {
        self.starved.load(Ordering::Relaxed)
    }

    pub(crate) fn is_producer_finished(&self) -> bool {
        self.producer_finished.load(Ordering::Relaxed)
    }

    pub(crate) fn is_drained(&self) -> bool {
        self.drained.load(Ordering::Acquire)
    }

    pub(crate) fn is_complete(&self) -> bool {
        self.complete.load(Ordering::Acquire)
    }

    pub(crate) fn is_sounding(&self) -> bool {
        self.turn.load(Ordering::Acquire) == SOUNDING
    }

    pub(super) fn is_withdrawn(&self) -> bool {
        self.turn.load(Ordering::Acquire) == WITHDRAWN
    }

    #[must_use]
    pub(crate) fn withdraw(&self) -> bool {
        self.leave_the_wait_for(WITHDRAWN)
    }

    #[must_use]
    pub(super) fn claim(&self) -> bool {
        self.leave_the_wait_for(SOUNDING)
    }

    fn leave_the_wait_for(&self, turn: u8) -> bool {
        self.turn
            .compare_exchange(WAITING, turn, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }

    pub(super) fn record_pushed(&self, samples: usize) {
        self.buffered_samples.fetch_add(samples, Ordering::Relaxed);
    }

    pub(super) fn record_popped(&self, samples: usize) {
        let _ = self
            .buffered_samples
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |current| {
                Some(current.saturating_sub(samples))
            });
    }

    pub(super) fn record_played(&self, frames: u64) {
        self.frames_played.fetch_add(frames, Ordering::Relaxed);
    }

    pub(super) fn set_starved(&self, starved: bool) {
        self.starved.store(starved, Ordering::Relaxed);
    }

    pub(super) fn mark_producer_finished(&self) {
        self.producer_finished.store(true, Ordering::Relaxed);
    }

    pub(super) fn mark_drained(&self) {
        self.drained.store(true, Ordering::Release);
    }

    pub(super) fn mark_complete(&self) {
        self.complete.store(true, Ordering::Release);
    }
}
