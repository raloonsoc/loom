use std::borrow::Cow;

use loom_domain::YearRange;
use thiserror::Error;

use crate::album_query::{GENRE_PARAM, year_range_parameters};

pub const MAX_SONG_COUNT: u16 = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SongCount(u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SongCountError {
    #[error("song count must be at least 1")]
    Empty,
    #[error("song count must not exceed {MAX_SONG_COUNT}")]
    TooLarge,
}

impl SongCount {
    /// # Errors
    ///
    /// Returns [`SongCountError::Empty`] when `count` is zero and
    /// [`SongCountError::TooLarge`] when it exceeds [`MAX_SONG_COUNT`].
    pub const fn new(count: u16) -> Result<Self, SongCountError> {
        if count == 0 {
            return Err(SongCountError::Empty);
        }
        if count > MAX_SONG_COUNT {
            return Err(SongCountError::TooLarge);
        }

        Ok(Self(count))
    }

    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RandomSongFilter {
    pub genre: Option<String>,
    pub years: Option<YearRange>,
}

impl RandomSongFilter {
    pub(crate) fn parameters(&self) -> Vec<(&'static str, Cow<'_, str>)> {
        self.genre
            .as_deref()
            .map(|genre| (GENRE_PARAM, Cow::Borrowed(genre)))
            .into_iter()
            .chain(self.years.into_iter().flat_map(year_range_parameters))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_SONG_COUNT, SongCount, SongCountError};

    #[test]
    fn rejects_a_zero_song_count() {
        assert_eq!(SongCount::new(0), Err(SongCountError::Empty));
    }

    #[test]
    fn rejects_a_song_count_above_the_maximum() {
        assert_eq!(
            SongCount::new(MAX_SONG_COUNT + 1),
            Err(SongCountError::TooLarge)
        );
    }

    #[test]
    fn accepts_the_song_count_bounds() -> Result<(), SongCountError> {
        assert_eq!(SongCount::new(1)?.get(), 1);
        assert_eq!(SongCount::new(MAX_SONG_COUNT)?.get(), MAX_SONG_COUNT);

        Ok(())
    }
}
