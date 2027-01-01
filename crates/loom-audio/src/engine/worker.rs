mod launch;
mod levels;
mod native;
mod next;
mod recovery;
mod rest;
mod voice;

use std::{
    collections::HashSet,
    sync::{
        Arc,
        mpsc::{Receiver, RecvTimeoutError, Sender},
    },
    time::{Duration, Instant},
};

use loom_domain::{
    Advance, Crossfade, DecodedFormat, Normalization, OutputDeviceId, PlaybackEvent, PlaybackQueue,
    PlaybackState, Previous, SpatialAudio, StreamHealth, StreamQuality, Track, TrackFailure,
    TrackId, Volume,
};

use self::{
    next::Next,
    rest::OutputRest,
    voice::{Current, NativeVoice, Voice},
};
use super::{
    Command, Generation, Message, Rendition, Report, StreamTiming, TrackSource,
    events::Events,
    recovery::{PausedRecovery, Recovery, RecoveryPhase},
    state::{Input, Intent, State},
};
use crate::{
    AudioOutput, Codecs, NativePlayer, OutputError,
    output::{Relay, Transport},
};

const RING_DURATION: Duration = Duration::from_millis(500);
const MAX_CONSECUTIVE_FAILURES: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Opening {
    Track,
    Seek,
}

pub(super) type OpenOutput<O> = Box<dyn FnMut(Option<&OutputDeviceId>) -> Result<O, OutputError>>;

pub(super) struct Worker<O> {
    output: O,
    rest: OutputRest,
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
    next: Option<Next>,
    unfit_next: Option<TrackId>,
    relay: Option<Relay>,
    leaving: Option<Arc<Transport>>,
    crossfade: Crossfade,
    converted: HashSet<TrackId>,
    refused: Option<TrackId>,
    native: Option<Box<dyn NativePlayer>>,
    spatial_audio: SpatialAudio,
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
            rest: OutputRest::default(),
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
            next: None,
            unfit_next: None,
            relay: None,
            leaving: None,
            crossfade: Crossfade::default(),
            converted: HashSet::new(),
            refused: None,
            native: None,
            spatial_audio: SpatialAudio::default(),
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

    pub(super) fn with_native(mut self, native: Option<Box<dyn NativePlayer>>) -> Self {
        self.native = native;
        self
    }

    pub(super) fn run(mut self) {
        let mut next_tick = Instant::now() + self.timing.progress_interval;
        loop {
            let message = if self.has_nothing_to_watch() {
                let message = self.inbox.recv().map_err(RecvTimeoutError::from);
                next_tick = Instant::now() + self.timing.progress_interval;
                message
            } else {
                self.inbox
                    .recv_timeout(next_tick.saturating_duration_since(Instant::now()))
            };
            match message {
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
        self.silence_native();
        tracing::debug!("playback engine stopped");
    }

    fn handle(&mut self, command: Command) {
        self.follow_next();
        self.obey(command);
        self.revise_next();
    }

    fn obey(&mut self, command: Command) {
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
            Command::SetStreamQuality(quality) => {
                self.quality = quality;
                self.replace_next();
            }
            Command::SetCrossfade(crossfade) => {
                if self.crossfade != crossfade {
                    self.crossfade = crossfade;
                    self.replace_next();
                }
            }
            Command::SetSpatialAudio(spatial_audio) => {
                self.spatial_audio = spatial_audio;
                self.replan();
                self.replace_next();
            }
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
            Command::MoveUpcoming(queue_move) => {
                if self.queue.move_upcoming(&queue_move) {
                    self.publish_queue();
                }
            }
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

    fn on_report(&mut self, generation: Generation, report: Report) {
        self.follow_next();
        if self.is_about_next(generation) {
            self.on_next_report(report);
            return;
        }
        let Some(current) = self
            .current
            .as_mut()
            .filter(|current| current.generation == generation)
        else {
            tracing::trace!(generation = generation.0, "ignoring a stale decoder report");
            return;
        };
        match report {
            Report::Ready { position, format } => self.became_ready(position, format),
            Report::Failed(reason) => {
                let (track, rendition) = (current.track.clone(), current.rendition);
                if reason == TrackFailure::Undecodable
                    && Self::can_convert(self.queue.current(), rendition)
                {
                    self.reopen_converted(track);
                } else {
                    self.fail(track, reason);
                }
            }
            Report::Interrupted(reason) => self.on_interrupted(reason),
        }
    }

    fn became_ready(&mut self, position: Duration, format: DecodedFormat) {
        let Some(current) = self.current.as_mut() else {
            return;
        };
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

    fn can_convert(track: Option<&Track>, rendition: Rendition) -> bool {
        rendition == Rendition::Preferred
            && track.is_some_and(|track| !track.is_live() && !track.format.is_dolby_digital())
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
        self.converted.insert(track);
        self.reopen_in_place(position, opening, started);
    }

    fn tick(&mut self) {
        let now = Instant::now();
        self.follow_next();
        self.drop_finished_songs();
        self.tick_rest(now);
        if self.current.as_ref().is_some_and(Current::is_native) {
            self.tick_native(now);
            return;
        }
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
        let Voice::Samples { transport, .. } = &current.voice else {
            return;
        };
        if transport.is_drained() {
            tracing::debug!(track = %current.track, "track reached its end");
            self.end_track();
            return;
        }
        if transport.is_starved() {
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
        self.prepare_next(position);
    }

    fn tick_buffering(&mut self, now: Instant) {
        let Some(current) = &self.current else {
            return;
        };
        let Voice::Samples {
            format, transport, ..
        } = &current.voice
        else {
            return;
        };
        if transport.is_drained() {
            tracing::debug!(track = %current.track, "track reached its end while buffering");
            self.end_track();
            return;
        }
        let target = self.timing.rebuffer_samples(*format);
        if transport.buffered_samples() >= target || transport.is_producer_finished() {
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

    fn halt(&mut self) {
        self.recovery = None;
        self.paused_recovery = None;
        self.clear_timers();
        self.apply(Input::Halt);
        self.set_health(StreamHealth::Healthy);
        self.silence_native();
        self.forget_next();
        self.current = None;
        self.output.stop();
        self.rest = OutputRest::Awake;
    }

    fn clear_timers(&mut self) {
        self.loading_since = None;
        self.starved_since = None;
        self.buffering_since = None;
    }

    fn apply(&mut self, input: Input) {
        let before = self.state;
        self.state = before.on(input);
        let playing = self.wants_native_playing();
        self.gate_next();
        if let Some(current) = &self.current {
            current.set_gate(self.state.gate());
            if current.is_native()
                && self.state != before
                && let Some(native) = self.native.as_mut()
            {
                native.set_playing(playing);
            }
        }
        self.follow_rest();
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

    fn position(&self) -> Duration {
        self.current
            .as_ref()
            .map(Current::position)
            .or_else(|| self.recovery.map(|recovery| recovery.resume_at))
            .or_else(|| self.paused_recovery.map(|paused| paused.resume_at))
            .unwrap_or(Duration::ZERO)
    }
}
