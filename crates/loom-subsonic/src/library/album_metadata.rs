use loom_domain::{AlbumMetadata, DiscTitle, ExplicitStatus, ReleaseDate, ReleaseType};
use serde::Deserialize;

use super::known_year;

#[derive(Debug, Deserialize)]
pub(crate) struct NamePayload {
    name: String,
}

#[derive(Debug, Deserialize)]
struct DiscTitlePayload {
    disc: u32,
    title: String,
}

#[derive(Debug, Clone, Copy, Deserialize)]
struct ReleaseDatePayload {
    year: Option<u16>,
    month: Option<u8>,
    day: Option<u8>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AlbumMetadataPayload {
    sort_name: Option<String>,
    #[serde(default)]
    disc_titles: Vec<DiscTitlePayload>,
    #[serde(default)]
    release_types: Vec<String>,
    original_release_date: Option<ReleaseDatePayload>,
    #[serde(default)]
    record_labels: Vec<NamePayload>,
    #[serde(default)]
    moods: Vec<String>,
    is_compilation: Option<bool>,
    explicit_status: Option<String>,
}

impl From<AlbumMetadataPayload> for AlbumMetadata {
    fn from(payload: AlbumMetadataPayload) -> Self {
        let mut release_types: Vec<ReleaseType> = payload
            .release_types
            .iter()
            .map(String::as_str)
            .filter(|release_type| !release_type.is_empty())
            .map(ReleaseType::from)
            .collect();
        if payload.is_compilation == Some(true)
            && !release_types.contains(&ReleaseType::Compilation)
        {
            release_types.push(ReleaseType::Compilation);
        }
        Self {
            sort_name: present(payload.sort_name),
            disc_titles: payload
                .disc_titles
                .into_iter()
                .filter(|disc| !disc.title.trim().is_empty())
                .map(|disc| DiscTitle {
                    disc: disc.disc,
                    title: disc.title,
                })
                .collect(),
            release_types,
            original_release_date: payload.original_release_date.and_then(release_date),
            record_labels: names(payload.record_labels),
            moods: payload
                .moods
                .into_iter()
                .filter_map(|mood| present(Some(mood)))
                .collect(),
            explicit_status: payload
                .explicit_status
                .as_deref()
                .map_or_else(ExplicitStatus::default, ExplicitStatus::from),
        }
    }
}

pub(crate) fn genres(genres: Vec<NamePayload>, classic: Option<String>) -> Vec<String> {
    let genres = names(genres);
    if !genres.is_empty() {
        return genres;
    }
    present(classic).into_iter().collect()
}

fn names(payloads: Vec<NamePayload>) -> Vec<String> {
    payloads
        .into_iter()
        .filter_map(|payload| present(Some(payload.name)))
        .collect()
}

fn present(value: Option<String>) -> Option<String> {
    value.filter(|value| !value.trim().is_empty())
}

fn release_date(payload: ReleaseDatePayload) -> Option<ReleaseDate> {
    let year = known_year(payload.year)?;
    let month = payload.month.filter(|&month| month != 0);
    let day = payload.day.filter(|&day| day != 0);
    ReleaseDate::new(year, month, day)
        .inspect_err(|error| tracing::warn!(%error, "ignoring an invalid original release date"))
        .ok()
}

#[cfg(test)]
mod tests {
    use loom_domain::{
        AlbumDetail, AlbumMetadata, DiscTitle, ExplicitStatus, ReleaseDate, ReleaseType,
    };

    use crate::library::AlbumDetailPayload;
    use crate::{SubsonicError, parse_response};

    const NAVIDROME: &str =
        include_str!("../../tests/fixtures/navidrome_get_album_with_metadata.json");
    const GONIC: &str = include_str!("../../tests/fixtures/gonic_get_album.json");
    const COMPILATION_FLAG: &str = r#"{"subsonic-response":{"status":"ok","version":"1.16.1","album":{"id":"al-1","name":"Hits","genre":"Pop","isCompilation":true,"releaseTypes":[],"originalReleaseDate":{"year":1999,"month":3}}}}"#;
    const EMPTY_DATE: &str = r#"{"subsonic-response":{"status":"ok","version":"1.16.1","album":{"id":"al-1","name":"One","originalReleaseDate":{},"genres":[],"explicitStatus":""}}}"#;

    fn parse(fixture: &str) -> Result<AlbumDetail, SubsonicError> {
        parse_response::<AlbumDetailPayload>(fixture)?.into_detail()
    }

    #[test]
    fn parses_the_extended_metadata_navidrome_sends() -> Result<(), SubsonicError> {
        let album = parse(NAVIDROME)?.album;

        assert_eq!(album.genres, ["Folk", "Singer-Songwriter"]);
        assert_eq!(
            album.metadata,
            AlbumMetadata {
                sort_name: Some("blue deluxe edition".to_owned()),
                disc_titles: vec![
                    DiscTitle {
                        disc: 1,
                        title: "The Album".to_owned(),
                    },
                    DiscTitle {
                        disc: 2,
                        title: "Demos".to_owned(),
                    },
                ],
                release_types: vec![ReleaseType::Album, ReleaseType::Compilation],
                original_release_date: Some(ReleaseDate::Year(1971)),
                record_labels: vec!["Reprise".to_owned(), "Rhino".to_owned()],
                moods: vec!["Melancholy".to_owned(), "Intimate".to_owned()],
                explicit_status: ExplicitStatus::Clean,
            }
        );

        Ok(())
    }

    #[test]
    fn reports_a_year_only_original_release_without_month_or_day() -> Result<(), SubsonicError> {
        let date = parse(NAVIDROME)?.album.metadata.original_release_date;

        assert_eq!(date.map(ReleaseDate::year), Some(1971));
        assert_eq!(date.and_then(ReleaseDate::month), None);
        assert_eq!(date.and_then(ReleaseDate::day), None);

        Ok(())
    }

    #[test]
    fn parses_a_gonic_album_without_any_extended_metadata() -> Result<(), SubsonicError> {
        let album = parse(GONIC)?.album;

        assert_eq!(album.metadata, AlbumMetadata::default());
        assert_eq!(album.genres, Vec::<String>::new());

        Ok(())
    }

    #[test]
    fn marks_a_flagged_compilation_and_keeps_the_classic_genre() -> Result<(), SubsonicError> {
        let album = parse(COMPILATION_FLAG)?.album;

        assert_eq!(album.metadata.release_types, [ReleaseType::Compilation]);
        assert_eq!(album.genres, ["Pop"]);
        assert_eq!(
            album.metadata.original_release_date,
            Some(ReleaseDate::Month {
                year: 1999,
                month: 3
            })
        );

        Ok(())
    }

    #[test]
    fn treats_empty_metadata_objects_as_absent() -> Result<(), SubsonicError> {
        assert_eq!(parse(EMPTY_DATE)?.album.metadata, AlbumMetadata::default());

        Ok(())
    }
}
