use std::{
    sync::{
        Arc,
        mpsc::{Receiver, RecvTimeoutError, Sender},
    },
    time::{Duration, Instant},
};

use loom_domain::{
    Advance, Normalization, OutputDeviceId, PlayContext, PlaybackEvent, PlaybackQueue,
    PlaybackState, Previous, StreamHealth, StreamInterruption, StreamQuality, Track, TrackFailure,
    TrackId, Volume,
};

use super::{
    Command, Generation, Message, Rendition, Report, StreamTiming, TrackSource,
    decoder::DecodeJob,
    events::Events,
    recovery::{PausedRecovery, Recovery, RecoveryPhase},
    state::{Input, Intent, State},
};
use crate::{
    AudioFormat, AudioOutput, Codecs, OutputError,
    output::{Transport, sample_ring},
};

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
    rendition: Rendition,
    started: bool,
    base: Duration,
    format: AudioFormat,
    transport: Arc<Transport>,
}

impl Current {
    fn position(&self) -> Duration {
        self.base
            + self
                .format
                .sample_rate
                .duration_of(self.transport.frames_played())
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
    timing: StreamTiming,
    queue: PlaybackQueue,
    state: State,
    health: StreamHealth,
    current: Option<Current>,
    converted: Option<TrackId>,
    recovery: Option<Recovery>,
    paused_recovery: Option<PausedRecovery>,
    loading_since: Option<Instant>,
    starved_since: Option<Instant>,
    buffering_since: Option<Instant>,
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
            timing: StreamTiming::default(),
            queue: PlaybackQueue::default(),
            state: State::default(),
            health: StreamHealth::default(),
            current: None,
            converted: None,
            recovery: None,
            paused_recovery: None,
            loading_since: None,
            starved_since: None,
            buffering_since: None,
            generation: Generation::default(),
            volume: Volume::default(),
            quality: StreamQuality::default(),
            normalization: Normalization::default(),
            failures: 0,
        }
    }

    pub(super) fn with_timing(mut self, timing: StreamTiming) -> Self {
        self.timing = timing;
        self
    }

    pub(super) fn run(mut self) {
        let mut next_tick = Instant::now() + self.timing.progress_interval;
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
                next_tick = Instant::now() + self.timing.progress_interval;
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
            Command::Pause => self.pause(),
            Command::Resume => self.resume(),
            Command::Retry => self.retry(),
            Command::Seek(position) => {
                if self.state != State::Stopped {
                    self.open(Input::Seek, position);
                }
            }
            Command::Next => self.advance(Advance::Skip),
            Command::Previous => match self.queue.previous(self.position()) {
                Some(Previous::Moved) => self.start_current(),
                Some(Previous::RestartCurrent) => {
                    self.publish_queue();
                    self.open(Input::Load, Duration::ZERO);
                }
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

    fn pause(&mut self) {
        self.clear_timers();
        if let Some(recovery) = self.recovery
            && recovery.phase != RecoveryPhase::Confirming
        {
            self.recovery = None;
            self.paused_recovery = Some(PausedRecovery {
                resume_at: recovery.resume_at,
                track_started: recovery.track_started,
            });
            self.current = None;
            self.output.stop();
        }
        self.apply(Input::Pause);
        self.set_health(StreamHealth::Healthy);
    }

    fn resume(&mut self) {
        if self.state == State::Interrupted {
            self.retry();
            return;
        }
        if self.state == State::Paused
            && let Some(paused) = self.paused_recovery.take()
        {
            self.reopen_current(
                paused.resume_at,
                paused.track_started,
                StreamHealth::Healthy,
            );
            return;
        }
        self.apply(Input::Resume);
    }

    fn retry(&mut self) {
        if !matches!(
            self.state,
            State::Buffering
                | State::Reconnecting
                | State::Interrupted
                | State::Loading(Intent::Play)
        ) {
            return;
        }
        let (resume_at, track_started) = self.recovery_target();
        self.reopen_current(resume_at, track_started, StreamHealth::Buffering);
    }

    fn reopen_current(
        &mut self,
        position: Duration,
        track_started: bool,
        initial_health: StreamHealth,
    ) {
        self.recovery = None;
        self.paused_recovery = None;
        self.clear_timers();
        self.apply(Input::Load);
        self.set_health(initial_health);
        self.loading_since = Some(Instant::now());
        let opening = if track_started {
            Opening::Seek
        } else {
            Opening::Track
        };
        self.spawn_decoder(position, opening, track_started);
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
        let current = self.queue.current().map(|track| track.id.clone());
        let played = self.queue.played().map(|track| track.id.clone()).collect();
        let upcoming = self
            .queue
            .upcoming()
            .map(|track| track.id.clone())
            .collect();
        self.events.publish(PlaybackEvent::QueueChanged {
            current,
            played,
            upcoming,
        });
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
                let started_now = current.opening == Opening::Track && !current.started;
                current.started = true;
                self.failures = 0;
                if let Some(recovery) = self.recovery.as_mut() {
                    recovery.phase = RecoveryPhase::Confirming;
                }
                self.paused_recovery = None;
                self.clear_timers();
                self.set_health(StreamHealth::Healthy);
                if started_now {
                    self.events
                        .publish(PlaybackEvent::TrackStarted(track.clone()));
                }
                self.events
                    .publish(PlaybackEvent::StreamFormat { track, format });
                self.events.publish(PlaybackEvent::Progress { position });
                self.apply(Input::Ready);
            }
            Report::Failed(reason) => {
                let (track, rendition) = (current.track.clone(), current.rendition);
                if reason == TrackFailure::Undecodable && self.can_convert(rendition) {
                    self.reopen_converted(track);
                } else {
                    self.fail(track, reason);
                }
            }
            Report::Interrupted(reason) => self.on_interrupted(reason),
        }
    }

    fn can_convert(&self, rendition: Rendition) -> bool {
        rendition == Rendition::Preferred
            && self
                .queue
                .current()
                .is_some_and(|track| !track.is_live() && !track.format.is_dolby_digital())
    }

    fn reopen_converted(&mut self, track: TrackId) {
        let Some((opening, started)) = self
            .current
            .as_ref()
            .map(|current| (current.opening, current.started))
        else {
            return;
        };
        let position = self.position();
        tracing::info!(%track, "asking for a converted version of an undecodable track");
        self.converted = Some(track);
        self.clear_timers();
        self.apply(Input::Seek);
        if self.state == State::Loading(Intent::Play) {
            self.loading_since = Some(Instant::now());
        }
        self.spawn_decoder(position, opening, started);
    }

    fn on_interrupted(&mut self, reason: StreamInterruption) {
        if self.state == State::Stopped {
            return;
        }
        let (resume_at, track_started) = self.recovery_target();
        if matches!(self.state, State::Paused | State::Loading(Intent::Hold)) {
            self.paused_recovery = Some(PausedRecovery {
                resume_at,
                track_started,
            });
            self.clear_timers();
            self.current = None;
            self.output.stop();
            self.apply(Input::Ready);
            self.set_health(StreamHealth::Healthy);
            return;
        }
        let next_attempt = self
            .recovery
            .map_or(1, |recovery| recovery.attempt.saturating_add(1));
        self.clear_timers();
        self.current = None;
        self.output.stop();
        if next_attempt <= self.timing.max_reconnect_attempts {
            let delay = self.timing.reconnect_delay(next_attempt);
            tracing::warn!(
                ?reason,
                attempt = next_attempt,
                max_attempts = self.timing.max_reconnect_attempts,
                "audio stream interrupted, scheduling reconnect"
            );
            self.recovery = Some(Recovery {
                resume_at,
                track_started,
                attempt: next_attempt,
                reason,
                phase: RecoveryPhase::WaitingUntil(Instant::now() + delay),
            });
            self.apply(Input::Reconnect);
            self.set_health(StreamHealth::Reconnecting {
                attempt: next_attempt,
                max_attempts: self.timing.max_reconnect_attempts,
            });
            return;
        }
        tracing::warn!(?reason, "audio stream reconnect attempts exhausted");
        self.recovery = Some(Recovery {
            resume_at,
            track_started,
            attempt: self.timing.max_reconnect_attempts,
            reason,
            phase: RecoveryPhase::Exhausted,
        });
        self.apply(Input::Interrupt);
        self.set_health(StreamHealth::Interrupted(reason));
    }

    fn tick(&mut self) {
        let now = Instant::now();
        match self.state {
            State::Playing => self.tick_playing(now),
            State::Buffering => self.tick_buffering(now),
            State::Loading(Intent::Play) => self.tick_loading(now),
            State::Reconnecting => self.tick_reconnecting(now),
            State::Stopped | State::Loading(Intent::Hold) | State::Paused | State::Interrupted => {}
        }
    }

    fn tick_playing(&mut self, now: Instant) {
        let Some(current) = &self.current else {
            return;
        };
        if current.transport.is_drained() {
            tracing::debug!(track = %current.track, "track reached its end");
            self.advance(Advance::EndOfTrack);
            return;
        }
        if current.transport.is_starved() {
            let since = *self.starved_since.get_or_insert(now);
            if now.saturating_duration_since(since) >= self.timing.buffering_delay {
                tracing::debug!(track = %current.track, "audio buffer starved, entering buffering");
                self.buffering_since = Some(now);
                self.apply(Input::Starved);
                self.set_health(StreamHealth::Buffering);
                return;
            }
        } else {
            self.starved_since = None;
        }
        let position = current.position();
        if self.recovery.is_some_and(|recovery| {
            recovery.phase == RecoveryPhase::Confirming
                && position
                    >= recovery
                        .resume_at
                        .saturating_add(self.timing.stable_playback_duration)
        }) {
            self.recovery = None;
        }
        self.events.publish(PlaybackEvent::Progress { position });
    }

    fn tick_buffering(&mut self, now: Instant) {
        let Some(current) = &self.current else {
            return;
        };
        if current.transport.is_drained() {
            tracing::debug!(track = %current.track, "track reached its end while buffering");
            self.advance(Advance::EndOfTrack);
            return;
        }
        let target = self.timing.rebuffer_samples(current.format);
        if current.transport.buffered_samples() >= target
            || current.transport.is_producer_finished()
        {
            tracing::debug!(track = %current.track, "audio buffer refilled, resuming playback");
            self.buffering_since = None;
            self.starved_since = None;
            self.set_health(StreamHealth::Healthy);
            self.apply(Input::Refilled);
            return;
        }
        if self
            .buffering_since
            .is_some_and(|since| now.saturating_duration_since(since) >= self.timing.stalled_delay)
        {
            self.set_health(StreamHealth::Stalled);
        }
    }

    fn tick_loading(&mut self, now: Instant) {
        let Some(since) = self.loading_since else {
            return;
        };
        let elapsed = now.saturating_duration_since(since);
        if elapsed >= self.timing.loading_buffering_delay + self.timing.stalled_delay {
            self.set_health(StreamHealth::Stalled);
        } else if elapsed >= self.timing.loading_buffering_delay {
            self.set_health(StreamHealth::Buffering);
        }
    }

    fn tick_reconnecting(&mut self, now: Instant) {
        let Some(mut recovery) = self.recovery else {
            return;
        };
        let RecoveryPhase::WaitingUntil(deadline) = recovery.phase else {
            return;
        };
        if now < deadline {
            return;
        }
        recovery.phase = RecoveryPhase::Attempting;
        self.recovery = Some(recovery);
        let opening = if recovery.track_started {
            Opening::Seek
        } else {
            Opening::Track
        };
        self.spawn_decoder(recovery.resume_at, opening, recovery.track_started);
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
        self.spawn_decoder(position, opening, track_started);
    }

    fn spawn_decoder(&mut self, position: Duration, opening: Opening, started: bool) {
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
        let format = self.output.format();
        let (producer, consumer, transport) = sample_ring(format, RING_DURATION);
        transport.set_gate(self.state.gate());
        transport.set_volume(self.volume);
        transport.set_normalization(self.normalized_amplitude());
        self.current = Some(Current {
            track: track.id.clone(),
            generation: self.generation,
            opening,
            rendition,
            started,
            base: position,
            format,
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

    fn halt(&mut self) {
        self.recovery = None;
        self.paused_recovery = None;
        self.clear_timers();
        self.apply(Input::Halt);
        self.set_health(StreamHealth::Healthy);
        self.current = None;
        self.output.stop();
    }

    fn clear_timers(&mut self) {
        self.loading_since = None;
        self.starved_since = None;
        self.buffering_since = None;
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

    fn set_health(&mut self, health: StreamHealth) {
        if self.health == health {
            return;
        }
        self.health = health;
        self.events
            .publish(PlaybackEvent::StreamHealthChanged(health));
    }

    fn recovery_target(&self) -> (Duration, bool) {
        if let Some(recovery) = self.recovery
            && recovery.phase != RecoveryPhase::Confirming
        {
            return (recovery.resume_at, recovery.track_started);
        }
        let is_live = self.queue.current().is_some_and(Track::is_live);
        let resume_at = if is_live {
            Duration::ZERO
        } else {
            self.position()
        };
        let track_started = self.current.as_ref().is_some_and(|current| current.started)
            || self.recovery.is_some_and(|recovery| recovery.track_started);
        (resume_at, track_started)
    }

    fn position(&self) -> Duration {
        self.current
            .as_ref()
            .map(Current::position)
            .or_else(|| self.recovery.map(|recovery| recovery.resume_at))
            .or_else(|| self.paused_recovery.map(|paused| paused.resume_at))
            .unwrap_or(Duration::ZERO)
    }
}
