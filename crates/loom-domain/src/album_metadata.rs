use jiff::civil::Date;
use thiserror::Error;

const LAST_MONTH: u8 = 12;
const LAST_DAY: u8 = 31;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct AlbumMetadata {
    pub sort_name: Option<String>,
    pub disc_titles: Vec<DiscTitle>,
    pub release_types: Vec<ReleaseType>,
    pub original_release_date: Option<ReleaseDate>,
    pub record_labels: Vec<String>,
    pub moods: Vec<String>,
    pub explicit_status: ExplicitStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DiscTitle {
    pub disc: u32,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ReleaseType {
    Album,
    Ep,
    Single,
    Compilation,
    Live,
    Soundtrack,
    Remix,
    Demo,
    Mixtape,
    Other(String),
}

impl AsRef<str> for ReleaseType {
    fn as_ref(&self) -> &str {
        match self {
            Self::Album => "album",
            Self::Ep => "ep",
            Self::Single => "single",
            Self::Compilation => "compilation",
            Self::Live => "live",
            Self::Soundtrack => "soundtrack",
            Self::Remix => "remix",
            Self::Demo => "demo",
            Self::Mixtape => "mixtape",
            Self::Other(release_type) => release_type,
        }
    }
}

impl From<&str> for ReleaseType {
    fn from(release_type: &str) -> Self {
        match release_type.to_ascii_lowercase().as_str() {
            "album" => Self::Album,
            "ep" => Self::Ep,
            "single" => Self::Single,
            "compilation" => Self::Compilation,
            "live" => Self::Live,
            "soundtrack" => Self::Soundtrack,
            "remix" => Self::Remix,
            "demo" => Self::Demo,
            "mixtape" | "dj-mix" => Self::Mixtape,
            _ => Self::Other(release_type.to_owned()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ExplicitStatus {
    #[default]
    Unmarked,
    Explicit,
    Clean,
}

impl AsRef<str> for ExplicitStatus {
    fn as_ref(&self) -> &str {
        match self {
            Self::Unmarked => "",
            Self::Explicit => "explicit",
            Self::Clean => "clean",
        }
    }
}

impl From<&str> for ExplicitStatus {
    fn from(status: &str) -> Self {
        match status.to_ascii_lowercase().as_str() {
            "explicit" => Self::Explicit,
            "clean" => Self::Clean,
            _ => Self::Unmarked,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum InvalidReleaseDate {
    #[error("a release date needs a year above 0")]
    Year,
    #[error("a release month must be between 1 and {LAST_MONTH}, got {0}")]
    Month(u8),
    #[error("a release day must be between 1 and {LAST_DAY}, got {0}")]
    Day(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ReleaseDate {
    Year(u16),
    Month { year: u16, month: u8 },
    Day { year: u16, month: u8, day: u8 },
}

impl ReleaseDate {
    /// # Errors
    ///
    /// Returns an error when the year is 0, the month is outside 1–12, or the
    /// day is outside 1–31.
    pub fn new(year: u16, month: Option<u8>, day: Option<u8>) -> Result<Self, InvalidReleaseDate> {
        if year == 0 {
            return Err(InvalidReleaseDate::Year);
        }
        let Some(month) = month else {
            return Ok(Self::Year(year));
        };
        if !(1..=LAST_MONTH).contains(&month) {
            return Err(InvalidReleaseDate::Month(month));
        }
        let Some(day) = day else {
            return Ok(Self::Month { year, month });
        };
        if !(1..=LAST_DAY).contains(&day) {
            return Err(InvalidReleaseDate::Day(day));
        }
        Ok(Self::Day { year, month, day })
    }

    #[must_use]
    pub const fn year(self) -> u16 {
        match self {
            Self::Year(year) | Self::Month { year, .. } | Self::Day { year, .. } => year,
        }
    }

    #[must_use]
    pub const fn month(self) -> Option<u8> {
        match self {
            Self::Year(_) => None,
            Self::Month { month, .. } | Self::Day { month, .. } => Some(month),
        }
    }

    #[must_use]
    pub const fn day(self) -> Option<u8> {
        match self {
            Self::Year(_) | Self::Month { .. } => None,
            Self::Day { day, .. } => Some(day),
        }
    }

    #[must_use]
    pub fn years_ago_today(self, today: Date) -> Option<u16> {
        let Self::Day { year, month, day } = self else {
            return None;
        };
        let this_year = u16::try_from(today.year()).ok()?;
        let same_day =
            u8::try_from(today.month()) == Ok(month) && u8::try_from(today.day()) == Ok(day);
        (same_day && year < this_year).then(|| this_year - year)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_a_year_only_date_without_a_month_or_day() -> Result<(), InvalidReleaseDate> {
        let date = ReleaseDate::new(1971, None, None)?;

        assert_eq!(date, ReleaseDate::Year(1971));
        assert_eq!(date.month(), None);
        assert_eq!(date.day(), None);

        Ok(())
    }

    #[test]
    fn keeps_a_year_and_month_without_a_day() -> Result<(), InvalidReleaseDate> {
        assert_eq!(
            ReleaseDate::new(1971, Some(6), None)?,
            ReleaseDate::Month {
                year: 1971,
                month: 6
            }
        );

        Ok(())
    }

    #[test]
    fn drops_a_day_that_comes_without_a_month() -> Result<(), InvalidReleaseDate> {
        assert_eq!(
            ReleaseDate::new(1971, None, Some(22))?,
            ReleaseDate::Year(1971)
        );

        Ok(())
    }

    #[test]
    fn counts_the_years_since_a_release_on_todays_month_and_day() -> Result<(), InvalidReleaseDate>
    {
        let released = ReleaseDate::new(2021, Some(12), Some(4))?;

        assert_eq!(
            released.years_ago_today(jiff::civil::date(2026, 12, 4)),
            Some(5)
        );
        assert_eq!(
            released.years_ago_today(jiff::civil::date(2026, 12, 5)),
            None
        );
        assert_eq!(
            released.years_ago_today(jiff::civil::date(2021, 12, 4)),
            None
        );

        Ok(())
    }

    #[test]
    fn never_treats_a_year_or_month_only_release_as_an_anniversary()
    -> Result<(), InvalidReleaseDate> {
        let new_year = jiff::civil::date(2026, 1, 1);

        assert_eq!(
            ReleaseDate::new(1971, None, None)?.years_ago_today(new_year),
            None
        );
        assert_eq!(
            ReleaseDate::new(1971, Some(1), None)?.years_ago_today(new_year),
            None
        );

        Ok(())
    }

    #[test]
    fn rejects_impossible_dates() {
        assert_eq!(
            ReleaseDate::new(0, None, None),
            Err(InvalidReleaseDate::Year)
        );
        assert_eq!(
            ReleaseDate::new(1971, Some(13), None),
            Err(InvalidReleaseDate::Month(13))
        );
        assert_eq!(
            ReleaseDate::new(1971, Some(6), Some(0)),
            Err(InvalidReleaseDate::Day(0))
        );
    }

    #[test]
    fn reads_release_types_and_explicit_status_regardless_of_case() {
        assert_eq!(ReleaseType::from("EP"), ReleaseType::Ep);
        assert_eq!(
            ReleaseType::from("broadcast"),
            ReleaseType::Other("broadcast".to_owned())
        );
        assert_eq!(ExplicitStatus::from("Explicit"), ExplicitStatus::Explicit);
        assert_eq!(ExplicitStatus::from(""), ExplicitStatus::Unmarked);
    }

    #[test]
    fn release_types_and_explicit_status_read_back_what_they_write() {
        for release_type in [
            ReleaseType::Album,
            ReleaseType::Ep,
            ReleaseType::Single,
            ReleaseType::Compilation,
            ReleaseType::Live,
            ReleaseType::Soundtrack,
            ReleaseType::Remix,
            ReleaseType::Demo,
            ReleaseType::Mixtape,
            ReleaseType::Other("Broadcast".to_owned()),
        ] {
            assert_eq!(ReleaseType::from(release_type.as_ref()), release_type);
        }
        for status in [
            ExplicitStatus::Unmarked,
            ExplicitStatus::Explicit,
            ExplicitStatus::Clean,
        ] {
            assert_eq!(ExplicitStatus::from(status.as_ref()), status);
        }
    }
}
