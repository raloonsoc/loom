use std::{
    sync::{
        Arc,
        mpsc::{Receiver, RecvTimeoutError, Sender},
    },
    time::{Duration, Instant},
};

use loom_domain::{
    Advance, Normalization, OutputDeviceId, PlayContext, PlaybackEvent, PlaybackQueue,
    PlaybackState, Previous, StreamQuality, Track, TrackFailure, TrackId, Volume,
};

use super::{
    Command, Generation, Message, Report, TrackSource,
    decoder::DecodeJob,
    events::Events,
    state::{Input, State},
};
use crate::{
    AudioOutput, Codecs, OutputError, SampleRate,
    output::{Transport, sample_ring},
};

const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);
const RING_DURATION: Duration = Duration::from_millis(500);
const MAX_CONSECUTIVE_FAILURES: usize = 3;
const NEUTRAL_AMPLITUDE: f32 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Opening {
    Track,
    Seek,
}

struct Current {
    track: TrackId,
    generation: Generation,
    opening: Opening,
    base: Duration,
    rate: SampleRate,
    transport: Arc<Transport>,
}

impl Current {
    fn position(&self) -> Duration {
        self.base + self.rate.duration_of(self.transport.frames_played())
    }
}

pub(super) type OpenOutput<O> = Box<dyn FnMut(Option<&OutputDeviceId>) -> Result<O, OutputError>>;

pub(super) struct Worker<O> {
    output: O,
    open_output: OpenOutput<O>,
    source: Arc<dyn TrackSource>,
    codecs: Arc<Codecs>,
    inbox: Receiver<Message>,
    reports: Sender<Message>,
    events: Events,
    queue: PlaybackQueue,
    state: State,
    current: Option<Current>,
    generation: Generation,
    failures: usize,
    volume: Volume,
    quality: StreamQuality,
    normalization: Normalization,
}

impl<O: AudioOutput> Worker<O> {
    pub(super) fn new(
        output: O,
        open_output: OpenOutput<O>,
        source: Arc<dyn TrackSource>,
        codecs: Arc<Codecs>,
        inbox: Receiver<Message>,
        reports: Sender<Message>,
        events: Events,
    ) -> Self {
        Self {
            output,
            open_output,
            source,
            codecs,
            inbox,
            reports,
            events,
            queue: PlaybackQueue::default(),
            state: State::default(),
            current: None,
            generation: Generation::default(),
            volume: Volume::default(),
            quality: StreamQuality::default(),
            normalization: Normalization::default(),
            failures: 0,
        }
    }

    pub(super) fn run(mut self) {
        let mut next_tick = Instant::now() + PROGRESS_INTERVAL;
        loop {
            let timeout = next_tick.saturating_duration_since(Instant::now());
            match self.inbox.recv_timeout(timeout) {
                Ok(Message::Command(command)) => self.handle(command),
                Ok(Message::Decoder { generation, report }) => self.on_report(generation, report),
                Err(RecvTimeoutError::Timeout) => {}
                Ok(Message::Shutdown) | Err(RecvTimeoutError::Disconnected) => break,
            }
            if Instant::now() >= next_tick {
                self.tick();
                next_tick = Instant::now() + PROGRESS_INTERVAL;
            }
        }
        self.output.stop();
        tracing::debug!("playback engine stopped");
    }

    fn handle(&mut self, command: Command) {
        match command {
            Command::Play(queue) => {
                self.queue = queue;
                self.failures = 0;
                self.publish_queue();
                self.open(Input::Load, Duration::ZERO);
            }
            Command::Cue { queue, position } => {
                self.queue = queue;
                self.failures = 0;
                self.publish_queue();
                self.open(Input::Cue, position);
            }
            Command::Pause => self.apply(Input::Pause),
            Command::Resume => self.apply(Input::Resume),
            Command::Seek(position) => {
                if self.state != State::Stopped {
                    self.open(Input::Seek, position);
                }
            }
            Command::Next => self.advance(Advance::Skip),
            Command::Previous => match self.queue.previous(self.position()) {
                Some(Previous::Moved) => self.start_current(),
                Some(Previous::RestartCurrent) => self.open(Input::Load, Duration::ZERO),
                None => {}
            },
            Command::JumpTo(track) => {
                if self.queue.jump_to(&track).is_some() {
                    self.start_current();
                }
            }
            Command::Stop => self.halt(),
            Command::SetRepeat(repeat) => self.queue.set_repeat(repeat),
            Command::EnableShuffle(seed) => {
                self.queue.enable_shuffle(seed);
                self.publish_queue();
            }
            Command::DisableShuffle => {
                self.queue.disable_shuffle();
                self.publish_queue();
            }
            Command::SetVolume(volume) => self.set_volume(volume),
            Command::SetStreamQuality(quality) => self.quality = quality,
            Command::SetNormalization(normalization) => self.set_normalization(normalization),
            Command::Insert { tracks, placement } => {
                let was_empty = self.queue.current().is_none();
                self.queue.insert(tracks, placement);
                if was_empty {
                    self.start_current();
                } else {
                    self.publish_queue();
                }
            }
            Command::SetOutputDevice(device) => self.switch_output(device.as_ref()),
        }
    }

    fn switch_output(&mut self, device: Option<&OutputDeviceId>) {
        let output = match (self.open_output)(device) {
            Ok(output) => output,
            Err(error) => {
                tracing::warn!(%error, "could not open the chosen audio output, keeping the current one");
                return;
            }
        };
        self.output.stop();
        self.output = output;
        tracing::info!("audio output switched");
        if self.state != State::Stopped && self.current.is_some() {
            let position = self.position();
            self.open(Input::Seek, position);
        }
    }

    fn start_current(&mut self) {
        self.publish_queue();
        self.open(Input::Load, Duration::ZERO);
    }

    fn publish_queue(&self) {
        let played = self.queue.played().map(|track| track.id.clone()).collect();
        let upcoming = self
            .queue
            .upcoming()
            .map(|track| track.id.clone())
            .collect();
        self.events
            .publish(PlaybackEvent::QueueChanged { played, upcoming });
    }

    fn set_volume(&mut self, volume: Volume) {
        self.volume = volume;
        if let Some(current) = &self.current {
            current.transport.set_volume(volume);
        }
    }

    fn set_normalization(&mut self, normalization: Normalization) {
        self.normalization = normalization;
        if let Some(current) = &self.current {
            current
                .transport
                .set_normalization(self.normalized_amplitude());
        }
    }

    fn normalized_amplitude(&self) -> f32 {
        let Some(track) = self.queue.current() else {
            return NEUTRAL_AMPLITUDE;
        };
        let same_album = |neighbour: Option<&Track>| {
            track.album_id.is_some()
                && neighbour.is_some_and(|neighbour| neighbour.album_id == track.album_id)
        };
        let context =
            if same_album(self.queue.played().last()) || same_album(self.queue.upcoming().next()) {
                PlayContext::AlbumRun
            } else {
                PlayContext::Mixed
            };
        self.normalization.amplitude(track.replay_gain, context)
    }

    fn on_report(&mut self, generation: Generation, report: Report) {
        let Some(current) = self
            .current
            .as_mut()
            .filter(|current| current.generation == generation)
        else {
            tracing::trace!(generation = generation.0, "ignoring a stale decoder report");
            return;
        };
        match report {
            Report::Ready { position, format } => {
                current.base = position;
                let track = current.track.clone();
                let started = current.opening == Opening::Track;
                self.failures = 0;
                if started {
                    self.events
                        .publish(PlaybackEvent::TrackStarted(track.clone()));
                }
                self.events
                    .publish(PlaybackEvent::StreamFormat { track, format });
                self.events.publish(PlaybackEvent::Progress { position });
                self.apply(Input::Ready);
            }
            Report::Failed(reason) => {
                let track = current.track.clone();
                self.fail(track, reason);
            }
        }
    }

    fn tick(&mut self) {
        if self.state != State::Playing {
            return;
        }
        let Some(current) = &self.current else {
            return;
        };
        if current.transport.is_drained() {
            tracing::debug!(track = %current.track, "track reached its end");
            self.advance(Advance::EndOfTrack);
            return;
        }
        let position = current.position();
        self.events.publish(PlaybackEvent::Progress { position });
    }

    fn advance(&mut self, advance: Advance) {
        if self.queue.current().is_none() {
            return;
        }
        if self.queue.advance(advance).is_some() {
            self.start_current();
            return;
        }
        self.events.publish(PlaybackEvent::QueueFinished);
        self.halt();
    }

    fn fail(&mut self, track: TrackId, reason: TrackFailure) {
        tracing::warn!(%track, ?reason, "track failed");
        self.events
            .publish(PlaybackEvent::TrackFailed { track, reason });
        self.failures += 1;
        if self.failures >= MAX_CONSECUTIVE_FAILURES {
            tracing::warn!("too many consecutive track failures, stopping playback");
            self.halt();
            return;
        }
        self.advance(Advance::Skip);
    }

    fn open(&mut self, input: Input, position: Duration) {
        let Some(track) = self.queue.current().cloned() else {
            self.halt();
            return;
        };
        let opening = match (input, &self.current, self.state) {
            (Input::Seek, Some(current), State::Loading(_)) => current.opening,
            (Input::Seek, _, _) => Opening::Seek,
            _ => Opening::Track,
        };
        self.apply(input);
        self.generation = self.generation.next();
        let format = self.output.format();
        let (producer, consumer, transport) = sample_ring(format, RING_DURATION);
        transport.set_gate(self.state.gate());
        transport.set_volume(self.volume);
        transport.set_normalization(self.normalized_amplitude());
        self.current = Some(Current {
            track: track.id.clone(),
            generation: self.generation,
            opening,
            base: position,
            rate: format.sample_rate,
            transport,
        });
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

    fn halt(&mut self) {
        self.apply(Input::Halt);
        self.current = None;
        self.output.stop();
    }

    fn apply(&mut self, input: Input) {
        let before = self.state;
        self.state = before.on(input);
        if let Some(current) = &self.current {
            current.transport.set_gate(self.state.gate());
        }
        let after = PlaybackState::from(self.state);
        if PlaybackState::from(before) != after {
            self.events.publish(PlaybackEvent::StateChanged(after));
        }
    }

    fn position(&self) -> Duration {
        self.current
            .as_ref()
            .map_or(Duration::ZERO, Current::position)
    }
}
