use std::time::{Duration, Instant};

use super::{Current, Worker};
use crate::{
    AudioOutput,
    engine::state::{Input, Intent, State},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum OutputRest {
    #[default]
    Awake,
    Waiting(Instant),
    Suspended,
    Refused,
}

impl<O: AudioOutput> Worker<O> {
    pub(super) fn has_nothing_to_watch(&self) -> bool {
        !matches!(self.rest, OutputRest::Waiting(_))
            && !self.current.as_ref().is_some_and(Current::is_native)
            && matches!(
                self.state,
                State::Stopped | State::Loading(Intent::Hold) | State::Paused | State::Interrupted
            )
    }

    pub(super) fn follow_rest(&mut self) {
        let silent = matches!(self.state, State::Paused | State::Interrupted);
        match self.rest {
            OutputRest::Awake if silent => self.rest = OutputRest::Waiting(Instant::now()),
            OutputRest::Waiting(_) | OutputRest::Refused if !silent => {
                self.rest = OutputRest::Awake;
            }
            _ => {}
        }
    }

    pub(super) fn tick_rest(&mut self, now: Instant) {
        let OutputRest::Waiting(since) = self.rest else {
            return;
        };
        if now.saturating_duration_since(since) < self.timing.output_idle_delay {
            return;
        }
        self.rest = match self.output.suspend() {
            Ok(()) => {
                tracing::debug!("audio output suspended while nothing plays");
                OutputRest::Suspended
            }
            Err(error) => {
                tracing::debug!(%error, "the audio output cannot be suspended");
                OutputRest::Refused
            }
        };
    }

    pub(super) fn wake_output(&mut self, position: Duration) {
        if self.rest != OutputRest::Suspended {
            return;
        }
        self.rest = OutputRest::Awake;
        if let Err(error) = self.output.resume() {
            tracing::warn!(%error, "the audio output did not wake up, starting it again");
            self.open(Input::Seek, position);
        }
    }
}
