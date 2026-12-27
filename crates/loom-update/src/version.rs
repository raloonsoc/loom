use std::fmt;
use std::str::FromStr;

use thiserror::Error;

const TAG_PREFIX: char = 'v';
const SEPARATOR: char = '.';
const NIGHTLY_MARK: &str = "-nightly.";
const DATE_DIGITS: usize = 8;
const YEAR_FACTOR: u32 = 10_000;
const MONTH_FACTOR: u32 = 100;
const FIRST_MONTH: u32 = 1;
const LAST_MONTH: u32 = 12;
const FIRST_DAY: u32 = 1;
const LAST_DAY: u32 = 31;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("`{0}` is not a release version")]
pub struct InvalidVersion(String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AppVersion {
    major: u32,
    minor: u32,
    patch: u32,
    build: Build,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Build {
    Nightly(NightlyDate),
    Release,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct NightlyDate(u32);

impl AppVersion {
    #[must_use]
    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self {
            major,
            minor,
            patch,
            build: Build::Release,
        }
    }

    #[must_use]
    pub const fn is_nightly(&self) -> bool {
        matches!(self.build, Build::Nightly(_))
    }

    #[must_use]
    pub const fn release(self) -> Self {
        Self::new(self.major, self.minor, self.patch)
    }
}

impl NightlyDate {
    fn parse(text: &str) -> Option<Self> {
        if text.len() != DATE_DIGITS || !text.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        let date: u32 = text.parse().ok()?;
        let month = date % YEAR_FACTOR / MONTH_FACTOR;
        let day = date % MONTH_FACTOR;
        let valid =
            (FIRST_MONTH..=LAST_MONTH).contains(&month) && (FIRST_DAY..=LAST_DAY).contains(&day);
        valid.then_some(Self(date))
    }
}

impl FromStr for AppVersion {
    type Err = InvalidVersion;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let invalid = || InvalidVersion(text.to_owned());
        let unprefixed = text.strip_prefix(TAG_PREFIX).unwrap_or(text);
        let (numbers, build) = match unprefixed.split_once(NIGHTLY_MARK) {
            Some((numbers, date)) => (
                numbers,
                Build::Nightly(NightlyDate::parse(date).ok_or_else(invalid)?),
            ),
            None => (unprefixed, Build::Release),
        };
        let mut parts = numbers.split(SEPARATOR).map(str::parse::<u32>);
        let (Some(Ok(major)), Some(Ok(minor)), Some(Ok(patch)), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(invalid());
        };
        Ok(Self {
            build,
            ..Self::new(major, minor, patch)
        })
    }
}

impl fmt::Display for AppVersion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.{}.{}", self.major, self.minor, self.patch)?;
        match self.build {
            Build::Nightly(NightlyDate(date)) => write!(formatter, "{NIGHTLY_MARK}{date:08}"),
            Build::Release => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{AppVersion, InvalidVersion};

    #[test]
    fn reads_a_release_tag_with_or_without_the_v_prefix() {
        assert_eq!("v0.2.1".parse(), Ok(AppVersion::new(0, 2, 1)));
        assert_eq!("1.10.0".parse(), Ok(AppVersion::new(1, 10, 0)));
    }

    #[test]
    fn rejects_tags_that_are_not_three_numbers() {
        for tag in ["v1.2", "1.2.3.4", "1.2.3-rc1", "nightly", ""] {
            assert_eq!(
                tag.parse::<AppVersion>(),
                Err(InvalidVersion(tag.to_owned())),
                "{tag}"
            );
        }
    }

    #[test]
    fn reads_and_displays_a_nightly_version() {
        for (tag, shown) in [
            ("v0.2.1-nightly.20261227", "0.2.1-nightly.20261227"),
            ("1.10.0-nightly.20270105", "1.10.0-nightly.20270105"),
        ] {
            let version = tag.parse::<AppVersion>().map(|version| version.to_string());

            assert_eq!(version.as_deref(), Ok(shown), "{tag}");
        }
    }

    #[test]
    fn rejects_suffixes_that_are_not_a_dated_nightly() {
        for tag in [
            "1.2.3-nightly",
            "1.2.3-nightly.",
            "1.2.3-nightly.2026122",
            "1.2.3-nightly.202612270",
            "1.2.3-nightly.20261301",
            "1.2.3-nightly.20261200",
            "1.2.3-nightly.+2026122",
            "1.2.3-nightly.20261227.1",
            "1.2.3-beta.20261227",
            "1.2-nightly.20261227",
        ] {
            assert_eq!(
                tag.parse::<AppVersion>(),
                Err(InvalidVersion(tag.to_owned())),
                "{tag}"
            );
        }
    }

    #[test]
    fn a_nightly_sorts_between_the_previous_release_and_its_own() {
        let ascending = [
            "0.2.0",
            "0.2.1-nightly.20261227",
            "0.2.1-nightly.20261228",
            "0.2.1",
            "0.3.0",
        ]
        .map(|text| text.parse::<AppVersion>());

        for pair in ascending.windows(2) {
            assert!(
                matches!(pair, [Ok(older), Ok(newer)] if older < newer),
                "{pair:?}"
            );
        }
    }

    #[test]
    fn a_nightly_names_the_release_it_leads_to() {
        let nightly = "0.2.1-nightly.20261227".parse::<AppVersion>();

        assert_eq!(
            nightly.as_ref().map(|version| version.is_nightly()),
            Ok(true)
        );
        assert_eq!(
            nightly.map(AppVersion::release),
            Ok(AppVersion::new(0, 2, 1))
        );
        assert!(!AppVersion::new(0, 2, 1).is_nightly());
    }

    #[test]
    fn orders_versions_numerically_not_alphabetically() {
        assert!(AppVersion::new(0, 10, 0) > AppVersion::new(0, 9, 9));
        assert!(AppVersion::new(1, 0, 0) > AppVersion::new(0, 99, 99));
    }

    #[test]
    fn displays_without_the_tag_prefix() {
        assert_eq!(AppVersion::new(0, 2, 0).to_string(), "0.2.0");
    }
}
