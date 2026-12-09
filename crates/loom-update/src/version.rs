use std::fmt;
use std::str::FromStr;

use thiserror::Error;

const TAG_PREFIX: char = 'v';
const SEPARATOR: char = '.';

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("`{0}` is not a release version")]
pub struct InvalidVersion(String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AppVersion {
    major: u32,
    minor: u32,
    patch: u32,
}

impl AppVersion {
    #[must_use]
    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }
}

impl FromStr for AppVersion {
    type Err = InvalidVersion;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let digits = text.strip_prefix(TAG_PREFIX).unwrap_or(text);
        let mut parts = digits.split(SEPARATOR).map(str::parse::<u32>);
        let (Some(Ok(major)), Some(Ok(minor)), Some(Ok(patch)), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(InvalidVersion(text.to_owned()));
        };
        Ok(Self::new(major, minor, patch))
    }
}

impl fmt::Display for AppVersion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.{}.{}", self.major, self.minor, self.patch)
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
    fn orders_versions_numerically_not_alphabetically() {
        assert!(AppVersion::new(0, 10, 0) > AppVersion::new(0, 9, 9));
        assert!(AppVersion::new(1, 0, 0) > AppVersion::new(0, 99, 99));
    }

    #[test]
    fn displays_without_the_tag_prefix() {
        assert_eq!(AppVersion::new(0, 2, 0).to_string(), "0.2.0");
    }
}
