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
pub enum TrackFailure {
    Unavailable,
    Undecodable,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PlaybackEvent {
    StateChanged(PlaybackState),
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
        played: Vec<TrackId>,
        upcoming: Vec<TrackId>,
    },
    QueueFinished,
}
