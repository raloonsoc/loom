use std::time::{Duration, SystemTime};

const MIN_SCROBBLE_DURATION: Duration = Duration::from_secs(30);
const MAX_SCROBBLE_THRESHOLD: Duration = Duration::from_mins(4);
const MAX_PROGRESS_STEP: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Submission {
    NowPlaying,
    Played { started_at: SystemTime },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Scrobble {
    Due,
    NotDue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct ScrobbleTracker {
    threshold: Option<Duration>,
    listened: Duration,
    last_position: Option<Duration>,
    reported: bool,
}

impl ScrobbleTracker {
    #[must_use]
    pub fn new(duration: Option<Duration>) -> Self {
        Self {
            threshold: duration.and_then(threshold),
            ..Self::default()
        }
    }

    #[must_use]
    pub fn observe(&mut self, position: Duration) -> Scrobble {
        let step = self
            .last_position
            .replace(position)
            .and_then(|last| position.checked_sub(last))
            .filter(|step| *step <= MAX_PROGRESS_STEP)
            .unwrap_or_default();
        self.listened += step;
        let Some(threshold) = self.threshold else {
            return Scrobble::NotDue;
        };
        if self.reported || self.listened < threshold {
            return Scrobble::NotDue;
        }
        self.reported = true;
        Scrobble::Due
    }
}

fn threshold(duration: Duration) -> Option<Duration> {
    (duration > MIN_SCROBBLE_DURATION).then(|| (duration / 2).min(MAX_SCROBBLE_THRESHOLD))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{MAX_SCROBBLE_THRESHOLD, Scrobble, ScrobbleTracker};

    const STEP: Duration = Duration::from_millis(100);
    const FIVE_MINUTES: Duration = Duration::from_mins(5);

    fn listen(tracker: &mut ScrobbleTracker, from: Duration, to: Duration) -> usize {
        let mut due = 0;
        let mut position = from;
        while position <= to {
            if tracker.observe(position) == Scrobble::Due {
                due += 1;
            }
            position += STEP;
        }
        due
    }

    #[test]
    fn seeking_past_the_midpoint_does_not_count_as_listening() {
        let mut tracker = ScrobbleTracker::new(Some(FIVE_MINUTES));

        let due = listen(&mut tracker, Duration::ZERO, Duration::from_secs(10))
            + listen(
                &mut tracker,
                Duration::from_secs(180),
                Duration::from_secs(190),
            );

        assert_eq!(due, 0);
    }

    #[test]
    fn listening_to_half_the_track_scrobbles_exactly_once() {
        let mut tracker = ScrobbleTracker::new(Some(FIVE_MINUTES));

        let due = listen(&mut tracker, Duration::ZERO, Duration::from_secs(150));
        let later = listen(&mut tracker, Duration::from_secs(150), FIVE_MINUTES);

        assert_eq!((due, later), (1, 0));
    }

    #[test]
    fn long_tracks_scrobble_after_four_minutes() {
        let mut tracker = ScrobbleTracker::new(Some(Duration::from_mins(10)));

        let before = listen(
            &mut tracker,
            Duration::ZERO,
            MAX_SCROBBLE_THRESHOLD.saturating_sub(Duration::from_secs(1)),
        );
        let at = listen(
            &mut tracker,
            MAX_SCROBBLE_THRESHOLD.saturating_sub(Duration::from_secs(1)),
            MAX_SCROBBLE_THRESHOLD,
        );

        assert_eq!((before, at), (0, 1));
    }

    #[test]
    fn short_tracks_and_unknown_durations_never_scrobble() {
        for duration in [Some(Duration::from_secs(30)), None] {
            let mut tracker = ScrobbleTracker::new(duration);

            assert_eq!(
                listen(&mut tracker, Duration::ZERO, Duration::from_secs(30)),
                0
            );
        }
    }

    #[test]
    fn seeking_back_does_not_count_the_same_time_twice() {
        let mut tracker = ScrobbleTracker::new(Some(FIVE_MINUTES));

        let due = listen(&mut tracker, Duration::ZERO, Duration::from_secs(100))
            + listen(&mut tracker, Duration::ZERO, Duration::from_secs(49));

        assert_eq!(due, 0);
    }

    #[test]
    fn starting_mid_track_counts_only_what_is_heard() {
        let mut tracker = ScrobbleTracker::new(Some(FIVE_MINUTES));

        let due = listen(
            &mut tracker,
            Duration::from_secs(135),
            Duration::from_secs(284),
        );

        assert_eq!(due, 0);
    }
}
