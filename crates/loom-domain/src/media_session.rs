use std::path::PathBuf;
use std::time::Duration;

use crate::playback::PlaybackState;
use crate::volume::Volume;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SeekDirection {
    Forward,
    Backward,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SeekOffset {
    pub direction: SeekDirection,
    pub amount: Duration,
}

impl SeekOffset {
    #[must_use]
    pub fn apply(self, position: Duration, duration: Option<Duration>) -> Duration {
        match self.direction {
            SeekDirection::Backward => position.saturating_sub(self.amount),
            SeekDirection::Forward => {
                let target = position.saturating_add(self.amount);
                duration.map_or(target, |duration| target.min(duration))
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MediaControlRequest {
    Play,
    Pause,
    Toggle,
    Stop,
    Next,
    Previous,
    SeekTo(Duration),
    SeekBy(SeekOffset),
    SetVolume(Volume),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NowPlaying {
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub duration: Option<Duration>,
    pub position: Duration,
    pub state: PlaybackState,
    pub artwork: Option<PathBuf>,
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: Duration = Duration::from_secs(10);
    const TRACK_LENGTH: Duration = Duration::from_secs(180);

    fn offset(direction: SeekDirection) -> SeekOffset {
        SeekOffset {
            direction,
            amount: STEP,
        }
    }

    #[test]
    fn seeking_back_past_the_start_clamps_to_the_start_of_the_track() {
        let target =
            offset(SeekDirection::Backward).apply(Duration::from_secs(4), Some(TRACK_LENGTH));

        assert_eq!(target, Duration::ZERO);
    }

    #[test]
    fn seeking_back_moves_the_position_earlier() {
        let target =
            offset(SeekDirection::Backward).apply(Duration::from_secs(30), Some(TRACK_LENGTH));

        assert_eq!(target, Duration::from_secs(20));
    }

    #[test]
    fn seeking_forward_past_the_end_clamps_to_the_track_duration() {
        let target =
            offset(SeekDirection::Forward).apply(Duration::from_secs(175), Some(TRACK_LENGTH));

        assert_eq!(target, TRACK_LENGTH);
    }

    #[test]
    fn seeking_forward_without_a_known_duration_adds_the_offset() {
        let target = offset(SeekDirection::Forward).apply(Duration::from_secs(175), None);

        assert_eq!(target, Duration::from_secs(185));
    }
}
