use jiff::civil::{Date, Time};

const MORNING_STARTS: i8 = 5;
const AFTERNOON_STARTS: i8 = 12;
const EVENING_STARTS: i8 = 18;
const DATE_CAPTION_FORMAT: &str = "%A · %b %-d";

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

pub(super) fn date_caption(date: Date) -> String {
    date.strftime(DATE_CAPTION_FORMAT)
        .to_string()
        .to_uppercase()
}

#[cfg(test)]
mod tests {
    use jiff::civil::{date, time};

    use super::{DayPart, date_caption};

    #[test]
    fn greets_by_the_part_of_the_local_day() {
        assert_eq!(DayPart::from(time(5, 0, 0, 0)), DayPart::Morning);
        assert_eq!(DayPart::from(time(12, 0, 0, 0)), DayPart::Afternoon);
        assert_eq!(DayPart::from(time(18, 0, 0, 0)), DayPart::Evening);
    }

    #[test]
    fn late_night_and_the_small_hours_are_still_evening() {
        assert_eq!(DayPart::from(time(23, 30, 0, 0)), DayPart::Evening);
        assert_eq!(DayPart::from(time(4, 59, 0, 0)), DayPart::Evening);
        assert_eq!(DayPart::from(time(11, 59, 0, 0)), DayPart::Morning);
    }

    #[test]
    fn greets_a_user_west_of_utc_by_their_own_clock() -> Result<(), jiff::Error> {
        let late_evening = "2026-12-05T04:30:00Z"
            .parse::<jiff::Timestamp>()?
            .in_tz("America/New_York")?;

        assert_eq!(DayPart::from(late_evening.time()), DayPart::Evening);

        Ok(())
    }

    #[test]
    fn captions_the_date_with_the_weekday_and_short_month() {
        assert_eq!(date_caption(date(2026, 12, 4)), "FRIDAY · DEC 4");
    }
}
