use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use loom_domain::Volume;

const UNITY: f32 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Gate {
    Open,
    Closed,
}

#[derive(Debug)]
pub(crate) struct Transport {
    open: AtomicBool,
    frames_played: AtomicU64,
    drained: AtomicBool,
    gain: AtomicU32,
    normalization: AtomicU32,
}

impl Default for Transport {
    fn default() -> Self {
        Self {
            open: AtomicBool::default(),
            frames_played: AtomicU64::default(),
            drained: AtomicBool::default(),
            gain: AtomicU32::new(Volume::FULL.gain().to_bits()),
            normalization: AtomicU32::new(UNITY.to_bits()),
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
        self.open.store(gate == Gate::Open, Ordering::Relaxed);
    }

    pub(crate) fn gate(&self) -> Gate {
        if self.open.load(Ordering::Relaxed) {
            Gate::Open
        } else {
            Gate::Closed
        }
    }

    pub(crate) fn frames_played(&self) -> u64 {
        self.frames_played.load(Ordering::Relaxed)
    }

    pub(crate) fn is_drained(&self) -> bool {
        self.drained.load(Ordering::Relaxed)
    }

    pub(super) fn record_played(&self, frames: u64) {
        self.frames_played.fetch_add(frames, Ordering::Relaxed);
    }

    pub(super) fn mark_drained(&self) {
        self.drained.store(true, Ordering::Relaxed);
    }
}
