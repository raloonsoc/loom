use thiserror::Error;

const HIGHEST_RATING: u8 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Rating {
    #[default]
    Unrated,
    One,
    Two,
    Three,
    Four,
    Five,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("a rating must be between 0 and {HIGHEST_RATING} stars, got {0}")]
pub struct InvalidRating(u8);

impl Rating {
    pub const STARS: [Self; 5] = [Self::One, Self::Two, Self::Three, Self::Four, Self::Five];
}

impl TryFrom<u8> for Rating {
    type Error = InvalidRating;

    fn try_from(stars: u8) -> Result<Self, Self::Error> {
        match stars {
            0 => Ok(Self::Unrated),
            1 => Ok(Self::One),
            2 => Ok(Self::Two),
            3 => Ok(Self::Three),
            4 => Ok(Self::Four),
            HIGHEST_RATING => Ok(Self::Five),
            _ => Err(InvalidRating(stars)),
        }
    }
}

impl From<Rating> for u8 {
    fn from(rating: Rating) -> Self {
        match rating {
            Rating::Unrated => 0,
            Rating::One => 1,
            Rating::Two => 2,
            Rating::Three => 3,
            Rating::Four => 4,
            Rating::Five => HIGHEST_RATING,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{InvalidRating, Rating};

    #[test]
    fn reads_zero_as_unrated_and_one_to_five_as_stars() -> Result<(), InvalidRating> {
        assert_eq!(Rating::try_from(0)?, Rating::Unrated);
        for (stars, rating) in (1..=5).zip(Rating::STARS) {
            assert_eq!(Rating::try_from(stars)?, rating);
        }

        Ok(())
    }

    #[test]
    fn rejects_a_rating_above_five_stars() {
        assert_eq!(Rating::try_from(6), Err(InvalidRating(6)));
    }

    #[test]
    fn writes_each_rating_as_its_star_count() {
        assert_eq!(u8::from(Rating::Unrated), 0);
        assert_eq!(Rating::STARS.map(u8::from), [1, 2, 3, 4, 5]);
    }
}
