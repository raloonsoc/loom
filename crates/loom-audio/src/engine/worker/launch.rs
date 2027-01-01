use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use loom_domain::{StreamHealth, Track, TrackFailure};

use super::{Current, NativeVoice, Opening, RING_DURATION, Voice, Worker, rest::OutputRest};
use crate::{
    AudioOutput,
    engine::{
        Rendition,
        decoder::DecodeJob,
        state::{Input, Intent, State},
    },
    output::sample_ring,
};

impl<O: AudioOutput> Worker<O> {
    pub(super) fn open(&mut self, input: Input, position: Duration) {
        if self.queue.current().is_none() {
            self.halt();
            return;
        }
        let had_started = self.current.as_ref().is_some_and(|current| current.started)
            || self.recovery.is_some_and(|recovery| recovery.track_started)
            || self
                .paused_recovery
                .is_some_and(|paused| paused.track_started);
        let opening = match input {
            Input::Seek if had_started => Opening::Seek,
            _ => Opening::Track,
        };
        let track_started = opening == Opening::Seek;
        self.recovery = None;
        self.paused_recovery = None;
        self.clear_timers();
        self.apply(input);
        self.set_health(StreamHealth::Healthy);
        if self.state == State::Loading(Intent::Play) {
            self.loading_since = Some(Instant::now());
        }
        self.launch(position, opening, track_started);
    }

    pub(super) fn reopen_in_place(&mut self, position: Duration, opening: Opening, started: bool) {
        self.clear_timers();
        self.apply(Input::Seek);
        if self.state == State::Loading(Intent::Play) {
            self.loading_since = Some(Instant::now());
        }
        self.launch(position, opening, started);
    }

    pub(super) fn launch(&mut self, position: Duration, opening: Opening, started: bool) {
        let Some(track) = self.queue.current().cloned() else {
            self.halt();
            return;
        };
        self.generation = self.generation.next();
        let rendition = if self.converted.as_ref() == Some(&track.id) {
            Rendition::Compatible
        } else {
            Rendition::Preferred
        };
        let current = Current {
            track: track.id.clone(),
            generation: self.generation,
            opening,
            rendition,
            started,
            base: position,
            voice: Voice::Native(NativeVoice::opening()),
        };
        match self.native_plan(&track) {
            Some(plan) => self.launch_native(current, plan),
            None => self.launch_samples(current, track),
        }
    }

    fn launch_samples(&mut self, mut current: Current, track: Track) {
        self.silence_native();
        let format = self.output.format();
        let (producer, consumer, transport) = sample_ring(format, RING_DURATION);
        transport.set_gate(self.state.gate());
        transport.set_volume(self.volume);
        transport.set_normalization(self.normalized_amplitude());
        let position = current.base;
        let rendition = current.rendition;
        current.voice = Voice::Samples { format, transport };
        self.current = Some(current);
        self.rest = OutputRest::Awake;
        if let Err(error) = self.output.start(consumer) {
            tracing::error!(%error, "audio output failed to start");
            self.halt();
            return;
        }
        let failed = track.id.clone();
        let job = DecodeJob {
            track,
            position,
            quality: self.quality,
            rendition,
            generation: self.generation,
            format,
            source: Arc::clone(&self.source),
            codecs: Arc::clone(&self.codecs),
            producer,
            reports: self.reports.clone(),
        };
        if let Err(error) = job.spawn() {
            tracing::error!(%error, "failed to spawn the audio decoder");
            self.fail(failed, TrackFailure::Unavailable);
        }
    }
}
