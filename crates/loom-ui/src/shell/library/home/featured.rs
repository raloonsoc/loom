use jiff::civil::Date;
use jiff::{SignedDuration, Timestamp};
use loom_domain::{Album, ServerId};

pub(super) const FEATURED_ID: &str = "home-featured";
const FORGOTTEN_DAYS: i64 = 30;
const HOURS_PER_DAY: i64 = 24;
const FORGOTTEN_AFTER: SignedDuration = SignedDuration::from_hours(FORGOTTEN_DAYS * HOURS_PER_DAY);
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
const EPOCH_DAY_DIVISOR: i64 = 24;

pub(super) struct FeaturedDay<'a> {
    pub(super) today: Date,
    pub(super) now: Timestamp,
    pub(super) server: &'a ServerId,
}

impl FeaturedDay<'_> {
    pub(super) fn seed(&self) -> u64 {
        let mut hash = FNV_OFFSET;
        for byte in self.server.as_ref().as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        let epoch = jiff::civil::date(1970, 1, 1);
        let days = self.today.duration_since(epoch).as_hours() / EPOCH_DAY_DIVISOR;
        let days = u64::try_from(days).unwrap_or_default();
        hash.wrapping_add(days)
    }

    pub(super) fn forgotten(&self, album: &Album) -> bool {
        album
            .last_played
            .is_none_or(|played| self.now.duration_since(played) >= FORGOTTEN_AFTER)
    }
}

pub(super) fn forgotten_favorites<'a>(
    favorites: impl IntoIterator<Item = &'a Album>,
    day: &FeaturedDay<'_>,
) -> Vec<Album> {
    let mut forgotten: Vec<Album> = favorites
        .into_iter()
        .filter(|album| day.forgotten(album))
        .cloned()
        .collect();
    forgotten.sort_by_key(|album| album.id.clone());
    forgotten.dedup_by(|left, right| left.id == right.id);
    forgotten
}

pub(super) fn featured_album(
    favorites: &[Album],
    fallback: &[Album],
    day: &FeaturedDay<'_>,
) -> Option<Album> {
    let source = if favorites.is_empty() {
        fallback
    } else {
        favorites
    };
    let mut candidates: Vec<Album> = source.to_vec();
    candidates.sort_by(|left, right| left.id.cmp(&right.id));
    candidates.dedup_by(|left, right| left.id == right.id);
    if candidates.is_empty() {
        return None;
    }
    let seed = day.seed();
    let count = u64::try_from(candidates.len())
        .ok()
        .filter(|&count| count > 0)?;
    let index = usize::try_from(seed % count).ok()?;
    candidates.into_iter().nth(index)
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use jiff::civil::date;
    use jiff::{SignedDuration, Timestamp};
    use loom_domain::{Album, AlbumId, AlbumMetadata, ArtistCredits, Favorite, Rating, ServerId};

    use super::{FeaturedDay, featured_album, forgotten_favorites};

    const NOW: &str = "2026-12-04T12:00:00Z";
    const DAY: SignedDuration = SignedDuration::from_hours(24);

    fn album(id: &str, last_played: Option<Timestamp>) -> Result<Album, Box<dyn Error>> {
        Ok(Album {
            id: AlbumId::try_from(id)?,
            name: id.to_owned(),
            artists: ArtistCredits::default(),
            year: None,
            genres: Vec::new(),
            track_count: None,
            duration: None,
            cover_art: None,
            rating: Rating::Unrated,
            favorite: Favorite::Starred,
            last_played,
            metadata: AlbumMetadata::default(),
        })
    }

    fn favorites() -> Result<Vec<Album>, Box<dyn Error>> {
        ["blue", "funeral", "hounds", "ok-computer", "rumours"]
            .into_iter()
            .map(|id| album(id, None))
            .collect()
    }

    fn pick(
        favorites: &[Album],
        fallback: &[Album],
        day: i8,
        server: &ServerId,
    ) -> Result<Option<AlbumId>, Box<dyn Error>> {
        let featured_day = FeaturedDay {
            today: date(2026, 12, day),
            now: NOW.parse()?,
            server,
        };
        let forgotten = forgotten_favorites(favorites, &featured_day);
        Ok(featured_album(&forgotten, fallback, &featured_day).map(|album| album.id.clone()))
    }

    #[test]
    fn the_same_candidates_and_day_pick_the_same_album() -> Result<(), Box<dyn Error>> {
        let server = ServerId::try_from("server-1")?;
        let favorites = favorites()?;
        let mut shuffled = favorites.clone();
        shuffled.reverse();

        let first = pick(&favorites, &[], 4, &server)?;

        assert!(first.is_some());
        assert_eq!(pick(&favorites, &[], 4, &server)?, first);
        assert_eq!(pick(&shuffled, &[], 4, &server)?, first);

        Ok(())
    }

    #[test]
    fn fallback_order_and_duplicates_do_not_change_the_featured_pick() -> Result<(), Box<dyn Error>>
    {
        let server = ServerId::try_from("server-1")?;
        let fallback = favorites()?;
        let mut reversed = fallback.clone();
        reversed.reverse();
        let duplicated = [&fallback[..], &fallback[..2]].concat();

        for day in 1..=28 {
            let expected = pick(&[], &fallback, day, &server)?;
            assert!(expected.is_some());
            assert_eq!(pick(&[], &reversed, day, &server)?, expected);
            assert_eq!(pick(&[], &duplicated, day, &server)?, expected);
        }

        Ok(())
    }

    #[test]
    fn consecutive_days_pick_different_albums() -> Result<(), Box<dyn Error>> {
        let server = ServerId::try_from("server-1")?;
        let favorites = favorites()?;

        for day in 1..30 {
            assert_ne!(
                pick(&favorites, &[], day, &server)?,
                pick(&favorites, &[], day + 1, &server)?,
                "December {day} and the next day feature different albums"
            );
        }

        Ok(())
    }

    #[test]
    fn prefers_a_forgotten_favorite_over_one_played_yesterday() -> Result<(), Box<dyn Error>> {
        let server = ServerId::try_from("server-1")?;
        let now = NOW.parse::<Timestamp>()?;
        let favorites = vec![
            album("played-yesterday", Some(now.checked_sub(DAY)?))?,
            album("forgotten", Some(now.checked_sub(DAY * 90)?))?,
        ];

        for day in 1..=31 {
            assert_eq!(
                pick(&favorites, &[], day, &server)?,
                Some(AlbumId::try_from("forgotten")?)
            );
        }

        Ok(())
    }

    #[test]
    fn falls_back_to_random_albums_without_forgotten_favorites() -> Result<(), Box<dyn Error>> {
        let server = ServerId::try_from("server-1")?;
        let now = NOW.parse::<Timestamp>()?;
        let favorites = vec![album("played-today", Some(now))?];
        let fallback = vec![album("random", None)?];

        assert_eq!(
            pick(&favorites, &fallback, 4, &server)?,
            Some(AlbumId::try_from("random")?)
        );
        assert_eq!(pick(&[], &[], 4, &server)?, None);

        Ok(())
    }
}
