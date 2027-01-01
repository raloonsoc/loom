use std::time::{Duration, Instant};

use loom_domain::{StreamHealth, StreamInterruption, Track};

use super::{Opening, Worker};
use crate::{
    AudioOutput,
    engine::{
        recovery::{PausedRecovery, Recovery, RecoveryPhase},
        state::{Input, Intent, State},
    },
};

impl<O: AudioOutput> Worker<O> {
    pub(super) fn pause(&mut self) {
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

    pub(super) fn resume(&mut self) {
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
        let position = self.position();
        self.apply(Input::Resume);
        self.wake_output(position);
    }

    pub(super) fn retry(&mut self) {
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

    pub(super) fn reopen_current(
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
        self.silence_native();
        self.current = None;
        self.loading_since = Some(Instant::now());
        let opening = if track_started {
            Opening::Seek
        } else {
            Opening::Track
        };
        self.launch(position, opening, track_started);
    }

    pub(super) fn on_interrupted(&mut self, reason: StreamInterruption) {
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

    pub(super) fn tick_reconnecting(&mut self, now: Instant) {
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
        self.launch(recovery.resume_at, opening, recovery.track_started);
    }

    pub(super) fn recovery_target(&self) -> (Duration, bool) {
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
}
