use std::f32::consts::FRAC_PI_2;
use std::time::Duration;

use thiserror::Error;

use crate::library::{Track, TrackOrigin};

const LARGEST_SHARE_OF_A_SONG: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("a crossfade lasts {max} seconds at most, got {0}", max = Crossfade::MAX_SECONDS)]
pub struct CrossfadeTooLong(u8);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Crossfade(u8);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FadeLevels {
    pub leaving: f32,
    pub entering: f32,
}

impl Crossfade {
    pub const MAX_SECONDS: u8 = 12;
    pub const OFF: Self = Self(0);

    #[must_use]
    pub const fn seconds(self) -> u8 {
        self.0
    }

    #[must_use]
    pub const fn duration(self) -> Duration {
        Duration::from_secs(self.0 as u64)
    }

    #[must_use]
    pub fn between(self, current: &Track, next: &Track) -> Duration {
        let both_are_songs = [current, next]
            .iter()
            .all(|track| track.origin == TrackOrigin::Library);
        if !both_are_songs || current.id == next.id {
            return Duration::ZERO;
        }
        [current.duration, next.duration]
            .into_iter()
            .flatten()
            .filter(|duration| !duration.is_zero())
            .map(|duration| duration / LARGEST_SHARE_OF_A_SONG)
            .fold(self.duration(), Duration::min)
    }
}

impl TryFrom<u8> for Crossfade {
    type Error = CrossfadeTooLong;

    fn try_from(seconds: u8) -> Result<Self, Self::Error> {
        if seconds > Self::MAX_SECONDS {
            return Err(CrossfadeTooLong(seconds));
        }
        Ok(Self(seconds))
    }
}

impl FadeLevels {
    #[must_use]
    pub fn at(progress: f32) -> Self {
        let angle = progress.clamp(0.0, 1.0) * FRAC_PI_2;
        Self {
            leaving: angle.cos(),
            entering: angle.sin(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{Crossfade, CrossfadeTooLong, FadeLevels};
    use crate::library::{Track, TrackOrigin};
    use crate::queue::tests::track;
    use crate::radio::StationUrl;

    const TOLERANCE: f32 = 0.000_1;
    const STEPS: u8 = 20;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn song(id: &str, seconds: Option<u64>) -> Result<Track, Box<dyn std::error::Error>> {
        let mut track = track(id)?;
        track.duration = seconds.map(Duration::from_secs);
        Ok(track)
    }

    fn overlap(
        chosen: u8,
        current: Option<u64>,
        next: Option<u64>,
    ) -> Result<u64, Box<dyn std::error::Error>> {
        let length = Crossfade::try_from(chosen)?.between(&song("a", current)?, &song("b", next)?);
        Ok(length.as_secs())
    }

    #[test]
    fn lasts_what_was_chosen() -> TestResult {
        assert_eq!(overlap(6, Some(200), Some(180))?, 6);
        assert_eq!(overlap(0, Some(200), Some(180))?, 0);
        Ok(())
    }

    #[test]
    fn takes_no_more_than_a_third_of_the_shortest_song() -> TestResult {
        assert_eq!(overlap(12, Some(200), Some(30))?, 10);
        assert_eq!(overlap(12, Some(15), Some(200))?, 5);
        Ok(())
    }

    #[test]
    fn ignores_unknown_durations() -> TestResult {
        assert_eq!(overlap(6, None, None)?, 6);
        assert_eq!(overlap(6, Some(0), Some(9))?, 3);
        Ok(())
    }

    #[test]
    fn only_overlaps_two_different_songs() -> TestResult {
        let crossfade = Crossfade::try_from(6)?;
        let first = song("a", Some(200))?;
        let mut episode = song("b", Some(200))?;
        episode.origin = TrackOrigin::Podcast;
        let mut station = song("c", None)?;
        station.origin = TrackOrigin::Radio(StationUrl::try_from("http://radio.example/live")?);
        for other in [&episode, &station, &first] {
            assert_eq!(crossfade.between(&first, other), Duration::ZERO);
            assert_eq!(crossfade.between(other, &first), Duration::ZERO);
        }
        Ok(())
    }

    #[test]
    fn rejects_more_than_twelve_seconds() {
        assert_eq!(Crossfade::try_from(13), Err(CrossfadeTooLong(13)));
        assert_eq!(Crossfade::default(), Crossfade::OFF);
    }

    #[test]
    fn starts_and_ends_with_one_song() {
        assert_eq!(FadeLevels::at(-1.0), FadeLevels::at(0.0));
        assert_eq!(FadeLevels::at(2.0), FadeLevels::at(1.0));
        let start = FadeLevels::at(0.0);
        let end = FadeLevels::at(1.0);
        assert!((start.leaving - 1.0).abs() < TOLERANCE && start.entering.abs() < TOLERANCE);
        assert!(end.leaving.abs() < TOLERANCE && (end.entering - 1.0).abs() < TOLERANCE);
    }

    #[test]
    fn stays_as_loud_all_the_way() {
        for step in 0..=STEPS {
            let FadeLevels { leaving, entering } =
                FadeLevels::at(f32::from(step) / f32::from(STEPS));
            assert!((leaving.hypot(entering) - 1.0).abs() < TOLERANCE);
        }
    }
}
