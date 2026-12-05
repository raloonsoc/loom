use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Gate {
    Open,
    Closed,
}

#[derive(Debug, Default)]
pub(crate) struct Transport {
    open: AtomicBool,
    frames_played: AtomicU64,
    drained: AtomicBool,
}

impl Transport {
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
