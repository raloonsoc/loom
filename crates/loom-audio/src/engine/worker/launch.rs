use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use loom_domain::{StreamHealth, Track, TrackFailure, TrackOrigin};

use super::{Current, NativeVoice, Opening, RING_DURATION, Voice, Worker, rest::OutputRest};
use crate::{
    AudioOutput, SampleConsumer,
    engine::{
        Rendition,
        decoder::DecodeJob,
        state::{Input, Intent, State},
    },
    output::{Lane, sample_ring},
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
        self.forget_next();
        let current = self.opening_of(&track, position, opening, started);
        match self.native_plan(&track) {
            Some(plan) => self.launch_native(current, plan),
            None => self.launch_samples(current, track),
        }
    }

    fn launch_samples(&mut self, current: Current, track: Track) {
        self.silence_native();
        let failed = track.id.clone();
        let normalization = self.normalized_amplitude();
        let (current, lane, job) = self.prepare_samples(current, track, normalization);
        let (consumer, relay) = SampleConsumer::starting_with(lane);
        self.current = Some(current);
        self.relay = Some(relay);
        self.rest = OutputRest::Awake;
        if let Err(error) = self.output.start(consumer) {
            tracing::error!(%error, "audio output failed to start");
            self.halt();
            return;
        }
        if let Err(error) = job.spawn() {
            tracing::error!(%error, "failed to spawn the audio decoder");
            self.fail(failed, TrackFailure::Unavailable);
        }
    }

    pub(super) fn prepare_samples(
        &self,
        mut current: Current,
        track: Track,
        normalization: f32,
    ) -> (Current, Lane, DecodeJob) {
        let format = self.output.format();
        let longest_overlap = if track.origin == TrackOrigin::Library {
            self.crossfade.duration()
        } else {
            Duration::ZERO
        };
        let (producer, lane, transport) = sample_ring(format, RING_DURATION + longest_overlap);
        transport.set_gate(self.state.gate());
        transport.set_volume(self.volume);
        transport.set_normalization(normalization);
        let job = DecodeJob {
            track,
            position: current.base,
            quality: self.quality,
            rendition: current.rendition,
            generation: current.generation,
            format,
            source: Arc::clone(&self.source),
            codecs: Arc::clone(&self.codecs),
            producer,
            reports: self.reports.clone(),
        };
        current.voice = Voice::Samples {
            format,
            transport,
            longest_overlap,
        };
        (current, lane, job)
    }

    pub(super) fn opening_of(
        &mut self,
        track: &Track,
        position: Duration,
        opening: Opening,
        started: bool,
    ) -> Current {
        self.generation = self.generation.next();
        let rendition = if self.converted.contains(&track.id) {
            Rendition::Compatible
        } else {
            Rendition::Preferred
        };
        Current {
            track: track.id.clone(),
            generation: self.generation,
            opening,
            rendition,
            started,
            base: position,
            voice: Voice::Native(NativeVoice::opening()),
        }
    }
}
