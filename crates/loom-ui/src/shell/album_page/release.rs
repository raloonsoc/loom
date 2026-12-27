use std::borrow::Cow;

use loom_domain::{Album, AlbumMetadata, ReleaseType};

const ALBUM_EYEBROW: &str = "ALBUM";
const EP_EYEBROW: &str = "EP";
const SINGLE_EYEBROW: &str = "SINGLE";
const COMPILATION_EYEBROW: &str = "COMPILATION";
const LIVE_EYEBROW: &str = "LIVE";
const SOUNDTRACK_EYEBROW: &str = "SOUNDTRACK";
const REMIX_EYEBROW: &str = "REMIX";
const DEMO_EYEBROW: &str = "DEMO";
const MIXTAPE_EYEBROW: &str = "MIXTAPE";
const EYEBROW_SEPARATOR: &str = " · ";
const LABEL_SEPARATOR: &str = ", ";
const ORIGINAL_RELEASE_PREFIX: &str = "Originally released";

pub(super) fn eyebrow(metadata: &AlbumMetadata) -> String {
    if metadata.release_types.is_empty() {
        return ALBUM_EYEBROW.to_owned();
    }
    metadata
        .release_types
        .iter()
        .map(release_type_eyebrow)
        .collect::<Vec<_>>()
        .join(EYEBROW_SEPARATOR)
}

fn release_type_eyebrow(release_type: &ReleaseType) -> Cow<'static, str> {
    let known = match release_type {
        ReleaseType::Album => ALBUM_EYEBROW,
        ReleaseType::Ep => EP_EYEBROW,
        ReleaseType::Single => SINGLE_EYEBROW,
        ReleaseType::Compilation => COMPILATION_EYEBROW,
        ReleaseType::Live => LIVE_EYEBROW,
        ReleaseType::Soundtrack => SOUNDTRACK_EYEBROW,
        ReleaseType::Remix => REMIX_EYEBROW,
        ReleaseType::Demo => DEMO_EYEBROW,
        ReleaseType::Mixtape => MIXTAPE_EYEBROW,
        ReleaseType::Other(label) => return Cow::Owned(label.to_uppercase()),
    };
    Cow::Borrowed(known)
}

pub(super) fn original_release(album: &Album) -> Option<String> {
    let original = album.metadata.original_release_date?.year();
    if album.year == Some(original) {
        return None;
    }
    Some(format!("{ORIGINAL_RELEASE_PREFIX} {original}"))
}

pub(super) fn record_labels(metadata: &AlbumMetadata) -> Option<String> {
    if metadata.record_labels.is_empty() {
        return None;
    }
    Some(metadata.record_labels.join(LABEL_SEPARATOR))
}

pub(super) fn disc_title(metadata: &AlbumMetadata, disc: Option<u32>) -> Option<&str> {
    let disc = disc?;
    metadata
        .disc_titles
        .iter()
        .find(|title| title.disc == disc)
        .map(|title| title.title.as_str())
}

#[cfg(test)]
mod tests {
    use loom_domain::{AlbumId, ArtistCredits, DiscTitle, Favorite, Rating, ReleaseDate};

    use super::*;

    fn album(year: Option<u16>, metadata: AlbumMetadata) -> Option<Album> {
        Some(Album {
            id: AlbumId::try_from("album-1").ok()?,
            name: "Blue".to_owned(),
            artists: ArtistCredits::default(),
            year,
            genres: Vec::new(),
            track_count: None,
            duration: None,
            cover_art: None,
            rating: Rating::Unrated,
            favorite: Favorite::Unstarred,
            metadata,
            last_played: None,
        })
    }

    #[test]
    fn names_every_release_type_in_the_eyebrow() {
        let metadata = AlbumMetadata {
            release_types: vec![ReleaseType::Ep, ReleaseType::Live],
            ..AlbumMetadata::default()
        };

        assert_eq!(eyebrow(&metadata), "EP · LIVE");
        assert_eq!(eyebrow(&AlbumMetadata::default()), "ALBUM");
    }

    #[test]
    fn shows_the_original_year_of_a_reissue() {
        let reissue = album(
            Some(2021),
            AlbumMetadata {
                original_release_date: Some(ReleaseDate::Year(1971)),
                ..AlbumMetadata::default()
            },
        );

        assert_eq!(
            reissue.as_ref().and_then(original_release).as_deref(),
            Some("Originally released 1971")
        );
    }

    #[test]
    fn hides_the_original_year_when_it_matches_the_release_or_is_unknown() {
        let first_press = album(
            Some(1971),
            AlbumMetadata {
                original_release_date: Some(ReleaseDate::Year(1971)),
                ..AlbumMetadata::default()
            },
        );
        let classic = album(Some(1971), AlbumMetadata::default());

        assert_eq!(first_press.as_ref().and_then(original_release), None);
        assert_eq!(classic.as_ref().and_then(original_release), None);
    }

    #[test]
    fn finds_the_title_of_each_disc() {
        let metadata = AlbumMetadata {
            disc_titles: vec![DiscTitle {
                disc: 2,
                title: "Demos".to_owned(),
            }],
            ..AlbumMetadata::default()
        };

        assert_eq!(disc_title(&metadata, Some(2)), Some("Demos"));
        assert_eq!(disc_title(&metadata, Some(1)), None);
        assert_eq!(disc_title(&metadata, None), None);
    }

    #[test]
    fn joins_the_record_labels() {
        let metadata = AlbumMetadata {
            record_labels: vec!["Reprise".to_owned(), "Rhino".to_owned()],
            ..AlbumMetadata::default()
        };

        assert_eq!(record_labels(&metadata).as_deref(), Some("Reprise, Rhino"));
        assert_eq!(record_labels(&AlbumMetadata::default()), None);
    }
}
