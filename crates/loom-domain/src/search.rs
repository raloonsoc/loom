mod ranking;

pub use ranking::{MatchField, Ranked, RankedResults, ResultKind};

use std::fmt;
use std::str::FromStr;

use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("a search query must contain more than whitespace")]
pub struct EmptySearchQuery;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SearchQuery(String);

impl FromStr for SearchQuery {
    type Err = EmptySearchQuery;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            return Err(EmptySearchQuery);
        }

        Ok(Self(trimmed.to_owned()))
    }
}

impl TryFrom<&str> for SearchQuery {
    type Error = EmptySearchQuery;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        value.parse()
    }
}

impl AsRef<str> for SearchQuery {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SearchQuery {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_an_empty_query() {
        assert_eq!(SearchQuery::try_from(""), Err(EmptySearchQuery));
    }

    #[test]
    fn rejects_a_whitespace_only_query() {
        assert_eq!(SearchQuery::try_from(" \t\n "), Err(EmptySearchQuery));
    }

    #[test]
    fn trims_surrounding_whitespace() -> Result<(), EmptySearchQuery> {
        assert_eq!(SearchQuery::try_from("  joni ")?.as_ref(), "joni");

        Ok(())
    }
}
