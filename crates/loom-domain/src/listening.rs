use std::fmt;
use std::str::FromStr;
use std::time::{Duration, SystemTime};

use thiserror::Error;

use crate::id::TrackId;

const MAX_PROGRESS_STEP: Duration = Duration::from_secs(2);
const SECONDS_PER_DAY: u64 = 86_400;
const RETENTION_DAYS: u64 = 180;
const FINISHED_NAME: &str = "finished";
const SKIPPED_NAME: &str = "skipped";
const OTHER_NAME: &str = "other";

pub const LISTEN_RETENTION: Duration = Duration::from_secs(RETENTION_DAYS * SECONDS_PER_DAY);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct HeardTime {
    total: Duration,
    last_position: Option<Duration>,
}

impl HeardTime {
    pub fn observe(&mut self, position: Duration) {
        let step = self
            .last_position
            .replace(position)
            .and_then(|last| position.checked_sub(last))
            .filter(|step| *step <= MAX_PROGRESS_STEP)
            .unwrap_or_default();
        self.total += step;
    }

    #[must_use]
    pub const fn total(self) -> Duration {
        self.total
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum HistoryRecording {
    #[default]
    On,
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ListenEnd {
    Finished,
    Skipped,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("unknown way for a listen to end")]
pub struct UnknownListenEnd;

impl fmt::Display for ListenEnd {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Finished => FINISHED_NAME,
            Self::Skipped => SKIPPED_NAME,
            Self::Other => OTHER_NAME,
        })
    }
}

impl FromStr for ListenEnd {
    type Err = UnknownListenEnd;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            FINISHED_NAME => Ok(Self::Finished),
            SKIPPED_NAME => Ok(Self::Skipped),
            OTHER_NAME => Ok(Self::Other),
            _ => Err(UnknownListenEnd),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Listen {
    pub track: TrackId,
    pub started_at: SystemTime,
    pub heard: Duration,
    pub length: Option<Duration>,
    pub end: ListenEnd,
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{HeardTime, ListenEnd, UnknownListenEnd};

    const STEP: Duration = Duration::from_millis(100);

    fn hear(time: &mut HeardTime, from: Duration, to: Duration) {
        let mut position = from;
        while position <= to {
            time.observe(position);
            position += STEP;
        }
    }

    #[test]
    fn seeking_does_not_count_as_listening() {
        let mut time = HeardTime::default();

        hear(&mut time, Duration::ZERO, Duration::from_secs(10));
        hear(
            &mut time,
            Duration::from_secs(200),
            Duration::from_secs(205),
        );
        hear(&mut time, Duration::from_secs(50), Duration::from_secs(51));

        assert_eq!(time.total(), Duration::from_secs(16));
    }

    #[test]
    fn every_way_to_end_survives_a_round_trip_through_text() {
        for end in [ListenEnd::Finished, ListenEnd::Skipped, ListenEnd::Other] {
            assert_eq!(end.to_string().parse(), Ok(end));
        }
        assert_eq!("paused".parse::<ListenEnd>(), Err(UnknownListenEnd));
    }
}
