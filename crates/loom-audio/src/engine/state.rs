use loom_domain::PlaybackState;

use crate::output::Gate;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum State {
    #[default]
    Stopped,
    Loading(Intent),
    Playing,
    Buffering,
    Paused,
    Reconnecting,
    Interrupted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Intent {
    Play,
    Hold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Input {
    Load,
    Cue,
    Seek,
    Ready,
    Starved,
    Refilled,
    Reconnect,
    Interrupt,
    Pause,
    Resume,
    Halt,
}

impl State {
    pub(super) fn on(self, input: Input) -> Self {
        match (self, input) {
            (_, Input::Load)
            | (
                Self::Playing | Self::Buffering | Self::Reconnecting | Self::Interrupted,
                Input::Seek,
            )
            | (Self::Loading(_) | Self::Interrupted, Input::Resume) => Self::Loading(Intent::Play),
            (_, Input::Cue) | (Self::Paused, Input::Seek) | (Self::Loading(_), Input::Pause) => {
                Self::Loading(Intent::Hold)
            }
            (Self::Loading(Intent::Play) | Self::Buffering | Self::Reconnecting, Input::Ready)
            | (Self::Buffering, Input::Refilled)
            | (Self::Paused, Input::Resume) => Self::Playing,
            (Self::Playing, Input::Starved) => Self::Buffering,
            (
                Self::Loading(Intent::Play) | Self::Playing | Self::Buffering | Self::Reconnecting,
                Input::Reconnect,
            ) => Self::Reconnecting,
            (
                Self::Loading(Intent::Play) | Self::Playing | Self::Buffering | Self::Reconnecting,
                Input::Interrupt,
            ) => Self::Interrupted,
            (Self::Loading(Intent::Hold), Input::Ready)
            | (
                Self::Playing | Self::Buffering | Self::Reconnecting | Self::Interrupted,
                Input::Pause,
            ) => Self::Paused,
            (_, Input::Halt) => Self::Stopped,
            (state, _) => state,
        }
    }

    pub(super) fn gate(self) -> Gate {
        match self {
            Self::Playing => Gate::Open,
            Self::Stopped
            | Self::Loading(_)
            | Self::Buffering
            | Self::Paused
            | Self::Reconnecting
            | Self::Interrupted => Gate::Closed,
        }
    }
}

impl From<State> for PlaybackState {
    fn from(state: State) -> Self {
        match state {
            State::Stopped => Self::Stopped,
            State::Loading(_) | State::Buffering | State::Reconnecting => Self::Loading,
            State::Playing => Self::Playing,
            State::Paused | State::Interrupted => Self::Paused,
        }
    }
}

#[cfg(test)]
mod tests {
    use loom_domain::PlaybackState;

    use super::{Input, Intent, State};
    use crate::output::Gate;

    const LOADING_TO_PLAY: State = State::Loading(Intent::Play);
    const LOADING_TO_HOLD: State = State::Loading(Intent::Hold);
    const ALL_STATES: [State; 8] = [
        State::Stopped,
        LOADING_TO_PLAY,
        LOADING_TO_HOLD,
        State::Playing,
        State::Buffering,
        State::Paused,
        State::Reconnecting,
        State::Interrupted,
    ];

    #[test]
    fn loading_a_track_always_starts_loading_to_play() {
        for state in ALL_STATES {
            assert_eq!(state.on(Input::Load), LOADING_TO_PLAY, "from {state:?}");
        }
    }

    #[test]
    fn cueing_a_track_always_loads_it_to_hold() {
        for state in ALL_STATES {
            assert_eq!(state.on(Input::Cue), LOADING_TO_HOLD, "from {state:?}");
        }
    }

    #[test]
    fn seeking_keeps_playing_or_paused() {
        assert_eq!(State::Playing.on(Input::Seek), LOADING_TO_PLAY);
        assert_eq!(State::Buffering.on(Input::Seek), LOADING_TO_PLAY);
        assert_eq!(State::Reconnecting.on(Input::Seek), LOADING_TO_PLAY);
        assert_eq!(State::Interrupted.on(Input::Seek), LOADING_TO_PLAY);
        assert_eq!(State::Paused.on(Input::Seek), LOADING_TO_HOLD);
        assert_eq!(LOADING_TO_PLAY.on(Input::Seek), LOADING_TO_PLAY);
        assert_eq!(LOADING_TO_HOLD.on(Input::Seek), LOADING_TO_HOLD);
        assert_eq!(State::Stopped.on(Input::Seek), State::Stopped);
    }

    #[test]
    fn a_loaded_track_plays_or_holds_as_intended() {
        assert_eq!(LOADING_TO_PLAY.on(Input::Ready), State::Playing);
        assert_eq!(LOADING_TO_HOLD.on(Input::Ready), State::Paused);
        assert_eq!(State::Reconnecting.on(Input::Ready), State::Playing);
        assert_eq!(State::Buffering.on(Input::Ready), State::Playing);
    }

    #[test]
    fn readiness_outside_active_loading_changes_nothing() {
        for state in [
            State::Stopped,
            State::Playing,
            State::Paused,
            State::Interrupted,
        ] {
            assert_eq!(state.on(Input::Ready), state);
        }
    }

    #[test]
    fn starvation_and_refill_only_apply_between_playing_and_buffering() {
        assert_eq!(State::Playing.on(Input::Starved), State::Buffering);
        assert_eq!(State::Buffering.on(Input::Refilled), State::Playing);
        for state in [
            State::Stopped,
            LOADING_TO_PLAY,
            LOADING_TO_HOLD,
            State::Buffering,
            State::Paused,
            State::Reconnecting,
            State::Interrupted,
        ] {
            assert_eq!(state.on(Input::Starved), state, "starved from {state:?}");
        }
        for state in [
            State::Stopped,
            LOADING_TO_PLAY,
            LOADING_TO_HOLD,
            State::Playing,
            State::Paused,
            State::Reconnecting,
            State::Interrupted,
        ] {
            assert_eq!(state.on(Input::Refilled), state, "refilled from {state:?}");
        }
    }

    #[test]
    fn reconnect_and_interrupt_never_trigger_when_paused_or_stopped() {
        for active in [
            LOADING_TO_PLAY,
            State::Playing,
            State::Buffering,
            State::Reconnecting,
        ] {
            assert_eq!(active.on(Input::Reconnect), State::Reconnecting);
            assert_eq!(active.on(Input::Interrupt), State::Interrupted);
        }
        for inactive in [State::Stopped, LOADING_TO_HOLD, State::Paused] {
            assert_eq!(inactive.on(Input::Reconnect), inactive);
            assert_eq!(inactive.on(Input::Interrupt), inactive);
        }
    }

    #[test]
    fn pause_and_resume_toggle_playback_and_the_loading_intent() {
        assert_eq!(State::Playing.on(Input::Pause), State::Paused);
        assert_eq!(State::Buffering.on(Input::Pause), State::Paused);
        assert_eq!(State::Reconnecting.on(Input::Pause), State::Paused);
        assert_eq!(State::Interrupted.on(Input::Pause), State::Paused);
        assert_eq!(State::Paused.on(Input::Resume), State::Playing);
        assert_eq!(State::Interrupted.on(Input::Resume), LOADING_TO_PLAY);
        assert_eq!(LOADING_TO_PLAY.on(Input::Pause), LOADING_TO_HOLD);
        assert_eq!(LOADING_TO_HOLD.on(Input::Resume), LOADING_TO_PLAY);
        assert_eq!(State::Stopped.on(Input::Pause), State::Stopped);
        assert_eq!(State::Stopped.on(Input::Resume), State::Stopped);
        assert_eq!(State::Paused.on(Input::Pause), State::Paused);
        assert_eq!(State::Playing.on(Input::Resume), State::Playing);
    }

    #[test]
    fn halting_always_stops() {
        for state in ALL_STATES {
            assert_eq!(state.on(Input::Halt), State::Stopped, "from {state:?}");
        }
    }

    #[test]
    fn only_playing_opens_the_output_gate() {
        for state in ALL_STATES {
            let expected = if state == State::Playing {
                Gate::Open
            } else {
                Gate::Closed
            };
            assert_eq!(state.gate(), expected, "for {state:?}");
        }
    }

    #[test]
    fn maps_engine_states_to_public_playback_states() {
        assert_eq!(
            PlaybackState::from(State::Buffering),
            PlaybackState::Loading
        );
        assert_eq!(
            PlaybackState::from(State::Reconnecting),
            PlaybackState::Loading
        );
        assert_eq!(
            PlaybackState::from(State::Interrupted),
            PlaybackState::Paused
        );
    }
}
