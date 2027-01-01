use std::cmp::Reverse;

use crate::album_metadata::ReleaseType;
use crate::id::CoverArtId;
use crate::library::{Album, ArtistDetail};

impl Album {
    #[must_use]
    pub fn is_short(&self) -> bool {
        self.metadata
            .release_types
            .iter()
            .any(|release| matches!(release, ReleaseType::Single | ReleaseType::Ep))
    }
}

impl ArtistDetail {
    #[must_use]
    pub fn newest_first(mut self) -> Self {
        self.albums.sort_by_key(|album| Reverse(album.year));
        self
    }

    #[must_use]
    pub fn newest_cover(&self) -> Option<&CoverArtId> {
        self.albums
            .iter()
            .filter_map(|album| Some((album.year, album.cover_art.as_ref()?)))
            .min_by_key(|&(year, _)| Reverse(year))
            .map(|(_, cover)| cover)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::album_metadata::AlbumMetadata;
    use crate::credits::ArtistCredits;
    use crate::id::{AlbumId, ArtistId};
    use crate::library::{Artist, Favorite};
    use crate::rating::Rating;

    fn album(name: &str, year: Option<u16>, release_types: Vec<ReleaseType>) -> Album {
        let Ok(id) = AlbumId::try_from(name) else {
            unreachable!("the test names are valid");
        };
        Album {
            id,
            name: name.to_owned(),
            artists: ArtistCredits::default(),
            year,
            genres: Vec::new(),
            track_count: None,
            duration: None,
            cover_art: CoverArtId::try_from(format!("cover-{name}")).ok(),
            rating: Rating::Unrated,
            favorite: Favorite::Unstarred,
            last_played: None,
            metadata: AlbumMetadata {
                release_types,
                ..AlbumMetadata::default()
            },
        }
    }

    fn artist(albums: Vec<Album>) -> ArtistDetail {
        let Ok(id) = ArtistId::try_from("artist") else {
            unreachable!("the test name is valid");
        };
        ArtistDetail {
            artist: Artist {
                id,
                name: "Artist".to_owned(),
                album_count: None,
                cover_art: None,
                favorite: Favorite::Unstarred,
            },
            albums,
        }
    }

    fn names(detail: &ArtistDetail) -> Vec<&str> {
        detail
            .albums
            .iter()
            .map(|album| album.name.as_str())
            .collect()
    }

    #[test]
    fn a_single_or_an_ep_is_short_and_any_other_release_is_not() {
        for (types, short) in [
            (vec![], false),
            (vec![ReleaseType::Album], false),
            (vec![ReleaseType::Live], false),
            (vec![ReleaseType::Single], true),
            (vec![ReleaseType::Remix, ReleaseType::Ep], true),
        ] {
            assert_eq!(
                album("a", None, types.clone()).is_short(),
                short,
                "{types:?}"
            );
        }
    }

    #[test]
    fn the_newest_go_first_and_those_without_a_year_last() {
        let detail = artist(vec![
            album("unknown", None, vec![]),
            album("old", Some(1971), vec![]),
            album("new", Some(2024), vec![]),
            album("also new", Some(2024), vec![]),
        ])
        .newest_first();
        assert_eq!(names(&detail), ["new", "also new", "old", "unknown"]);
    }

    #[test]
    fn the_newest_cover_skips_albums_without_one() {
        let mut bare = album("new", Some(2024), vec![]);
        bare.cover_art = None;
        let detail = artist(vec![
            album("old", Some(1971), vec![]),
            bare,
            album("middle", Some(2001), vec![]),
            album("same year", Some(2001), vec![]),
        ]);
        assert_eq!(
            detail.newest_cover().map(AsRef::as_ref),
            Some("cover-middle")
        );
        assert_eq!(artist(Vec::new()).newest_cover(), None);
    }
}
