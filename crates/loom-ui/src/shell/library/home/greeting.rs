use std::time::SystemTime;

use jiff::civil::Time;
use jiff::tz::TimeZone;
use jiff::{Timestamp, ZonedDateTime};

const MORNING_STARTS: i8 = 5;
const AFTERNOON_STARTS: i8 = 12;
const EVENING_STARTS: i8 = 18;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DayPart {
    Morning,
    Afternoon,
    Evening,
}

impl From<Time> for DayPart {
    fn from(time: Time) -> Self {
        match time.hour() {
            hour if (MORNING_STARTS..AFTERNOON_STARTS).contains(&hour) => Self::Morning,
            hour if (AFTERNOON_STARTS..EVENING_STARTS).contains(&hour) => Self::Afternoon,
            _ => Self::Evening,
        }
    }
}

impl DayPart {
    pub(super) const fn greeting(self) -> &'static str {
        match self {
            Self::Morning => "Good morning",
            Self::Afternoon => "Good afternoon",
            Self::Evening => "Good evening",
        }
    }
}

pub(super) struct Today {
    pub(super) now: ZonedDateTime,
    pub(super) part: DayPart,
}

impl Today {
    pub(super) fn at(wall: SystemTime) -> Self {
        let timestamp = Timestamp::try_from(wall).unwrap_or_else(|_| Timestamp::now());
        let now = timestamp.to_zoned_datetime(TimeZone::system());
        Self {
            part: DayPart::from(now.time()),
            now,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use super::DayPart;

    #[test]
    fn splits_the_day_into_morning_afternoon_and_evening() {
        for (hour, minute, expected) in [
            (5, 0, DayPart::Morning),
            (11, 59, DayPart::Morning),
            (12, 0, DayPart::Afternoon),
            (17, 59, DayPart::Afternoon),
            (18, 0, DayPart::Evening),
            (23, 30, DayPart::Evening),
            (4, 59, DayPart::Evening),
        ] {
            assert_eq!(
                DayPart::from(jiff::civil::time(hour, minute, 0, 0)),
                expected
            );
        }
        assert_eq!(DayPart::Morning.greeting(), "Good morning");
        assert_eq!(DayPart::Afternoon.greeting(), "Good afternoon");
        assert_eq!(DayPart::Evening.greeting(), "Good evening");
    }

    #[test]
    fn greets_for_the_zone_local_hour() -> Result<(), Box<dyn Error>> {
        let now: jiff::ZonedDateTime = "2026-12-05T04:30:00Z[America/New_York]".parse()?;
        assert_eq!(DayPart::from(now.time()), DayPart::Evening);
        Ok(())
    }
}
