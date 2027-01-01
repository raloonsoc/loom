use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use loom_domain::{OutputDeviceId, Surround, TrackId, Volume};

use super::Opening;
use crate::{
    AudioFormat,
    engine::{Generation, Rendition},
    output::{Gate, Transport},
};

pub(super) struct NativeVoice {
    pub(super) opening_since: Option<Instant>,
    pub(super) surround: Option<Surround>,
    pub(super) device: Option<OutputDeviceId>,
    pub(super) route_checked: Instant,
}

pub(super) enum Voice {
    Samples {
        format: AudioFormat,
        transport: Arc<Transport>,
        longest_overlap: Duration,
    },
    Native(NativeVoice),
}

pub(super) struct Current {
    pub(super) track: TrackId,
    pub(super) generation: Generation,
    pub(super) opening: Opening,
    pub(super) rendition: Rendition,
    pub(super) started: bool,
    pub(super) base: Duration,
    pub(super) voice: Voice,
}

impl Current {
    pub(super) fn position(&self) -> Duration {
        match &self.voice {
            Voice::Samples {
                format, transport, ..
            } => self.base + format.sample_rate.duration_of(transport.frames_played()),
            Voice::Native(_) => self.base,
        }
    }

    pub(super) fn transport(&self) -> Option<&Arc<Transport>> {
        match &self.voice {
            Voice::Samples { transport, .. } => Some(transport),
            Voice::Native(_) => None,
        }
    }

    pub(super) fn is_native(&self) -> bool {
        matches!(self.voice, Voice::Native(_))
    }

    pub(super) fn set_levels(&self, volume: Volume, normalization: f32) {
        if let Voice::Samples { transport, .. } = &self.voice {
            transport.set_volume(volume);
            transport.set_normalization(normalization);
        }
    }

    pub(super) fn set_gate(&self, gate: Gate) {
        if let Voice::Samples { transport, .. } = &self.voice {
            transport.set_gate(gate);
        }
    }
}
