use std::time::Duration;

use crate::id::TrackId;
use crate::track_format::DecodedFormat;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PlaybackState {
    #[default]
    Stopped,
    Loading,
    Playing,
    Paused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StreamInterruption {
    ConnectionLost,
    TimedOut,
    ServerUnreachable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum StreamHealth {
    #[default]
    Healthy,
    Buffering,
    Stalled,
    Reconnecting {
        attempt: u8,
        max_attempts: u8,
    },
    Interrupted(StreamInterruption),
}

impl StreamHealth {
    #[must_use]
    pub const fn is_disrupted(self) -> bool {
        !matches!(self, Self::Healthy)
    }

    #[must_use]
    pub const fn is_interrupted(self) -> bool {
        matches!(self, Self::Interrupted(_))
    }

    #[must_use]
    pub const fn indicates_recovery_from(previous: Self) -> bool {
        matches!(
            previous,
            Self::Stalled | Self::Reconnecting { .. } | Self::Interrupted(_)
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TrackFailure {
    Unavailable,
    Undecodable,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PlaybackEvent {
    StateChanged(PlaybackState),
    StreamHealthChanged(StreamHealth),
    TrackStarted(TrackId),
    StreamFormat {
        track: TrackId,
        format: DecodedFormat,
    },
    Progress {
        position: Duration,
    },
    TrackFailed {
        track: TrackId,
        reason: TrackFailure,
    },
    QueueChanged {
        current: Option<TrackId>,
        played: Vec<TrackId>,
        upcoming: Vec<TrackId>,
    },
    QueueFinished,
}

#[cfg(test)]
mod tests {
    use super::{StreamHealth, StreamInterruption};

    #[test]
    fn stream_health_defaults_to_healthy() {
        assert_eq!(StreamHealth::default(), StreamHealth::Healthy);
        assert!(!StreamHealth::Healthy.is_disrupted());
        assert!(!StreamHealth::Healthy.is_interrupted());
    }

    #[test]
    fn distinguishes_disrupted_and_interrupted_stream_states() {
        let reconnecting = StreamHealth::Reconnecting {
            attempt: 1,
            max_attempts: 3,
        };
        let interrupted = StreamHealth::Interrupted(StreamInterruption::ConnectionLost);

        assert!(StreamHealth::Buffering.is_disrupted());
        assert!(StreamHealth::Stalled.is_disrupted());
        assert!(reconnecting.is_disrupted());
        assert!(interrupted.is_disrupted());

        assert!(!StreamHealth::Buffering.is_interrupted());
        assert!(!StreamHealth::Stalled.is_interrupted());
        assert!(!reconnecting.is_interrupted());
        assert!(interrupted.is_interrupted());
    }

    #[test]
    fn only_prolonged_disruptions_trigger_a_recovery_signal() {
        assert!(!StreamHealth::indicates_recovery_from(
            StreamHealth::Healthy
        ));
        assert!(!StreamHealth::indicates_recovery_from(
            StreamHealth::Buffering
        ));
        assert!(StreamHealth::indicates_recovery_from(StreamHealth::Stalled));
        assert!(StreamHealth::indicates_recovery_from(
            StreamHealth::Reconnecting {
                attempt: 1,
                max_attempts: 3,
            }
        ));
        assert!(StreamHealth::indicates_recovery_from(
            StreamHealth::Interrupted(StreamInterruption::TimedOut)
        ));
    }
}
