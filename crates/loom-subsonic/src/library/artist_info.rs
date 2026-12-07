use loom_domain::{Artist, ArtistInfo};
use serde::Deserialize;

use super::ArtistPayload;
use crate::html::plain_text;

#[derive(Debug, Deserialize)]
pub(crate) struct ArtistInfoPayload {
    #[serde(rename = "artistInfo2")]
    info: Option<ArtistInfoFields>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ArtistInfoFields {
    biography: Option<String>,
    music_brainz_id: Option<String>,
    last_fm_url: Option<String>,
    #[serde(default)]
    similar_artist: Vec<ArtistPayload>,
}

impl ArtistInfoPayload {
    pub(crate) fn into_info(self) -> ArtistInfo {
        let Some(info) = self.info else {
            return ArtistInfo::default();
        };

        ArtistInfo {
            biography: info
                .biography
                .as_deref()
                .map(plain_text)
                .as_deref()
                .and_then(non_empty),
            similar_artists: info
                .similar_artist
                .into_iter()
                .filter_map(|payload| {
                    Artist::try_from(payload)
                        .inspect_err(|error| {
                            tracing::warn!(%error, "skipping a similar artist the server sent without a valid id");
                        })
                        .ok()
                })
                .collect(),
            last_fm_url: info.last_fm_url.as_deref().and_then(non_empty),
            music_brainz_id: info.music_brainz_id.as_deref().and_then(non_empty),
        }
    }
}

fn non_empty(text: &str) -> Option<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(trimmed.to_owned())
}

#[cfg(test)]
mod tests {
    use loom_domain::{ArtistId, ArtistInfo, Favorite};

    use super::ArtistInfoPayload;
    use crate::{SubsonicError, parse_response};

    const NAVIDROME: &str = include_str!("../../tests/fixtures/navidrome_get_artist_info2.json");
    const WITHOUT_LAST_FM: &str =
        include_str!("../../tests/fixtures/navidrome_get_artist_info2_without_last_fm.json");
    const WITHOUT_INFO: &str = r#"{"subsonic-response":{"status":"ok","version":"1.16.1"}}"#;
    const INVALID_SIMILAR_ARTIST: &str = r#"{"subsonic-response":{"status":"ok","version":"1.16.1","artistInfo2":{"similarArtist":[{"id":"","name":"Ghost"},{"id":"ar-1","name":"Real"}]}}}"#;

    fn parse(fixture: &str) -> Result<ArtistInfo, SubsonicError> {
        Ok(parse_response::<ArtistInfoPayload>(fixture)?.into_info())
    }

    #[test]
    fn reads_the_biography_as_plain_text_without_html() -> Result<(), SubsonicError> {
        let biography = parse(NAVIDROME)?.biography.unwrap_or_default();

        assert_eq!(
            biography,
            "Joni Mitchell is a Canadian & American singer-songwriter. Her album Blue (1971) is often called \"one of the greatest\"."
        );
        assert!(!biography.contains(['<', '>']));
        assert!(!biography.contains("&amp;"));

        Ok(())
    }

    #[test]
    fn parses_similar_artists_and_external_links() -> Result<(), SubsonicError> {
        let info = parse(NAVIDROME)?;

        assert_eq!(
            info.similar_artists
                .iter()
                .map(|artist| (artist.id.clone(), artist.favorite))
                .collect::<Vec<_>>(),
            vec![
                (ArtistId::try_from("ar-carole-king")?, Favorite::Unstarred),
                (ArtistId::try_from("ar-leonard-cohen")?, Favorite::Starred),
            ]
        );
        assert_eq!(
            info.last_fm_url.as_deref(),
            Some("https://www.last.fm/music/Joni+Mitchell")
        );
        assert_eq!(
            info.music_brainz_id.as_deref(),
            Some("6c39ccd1-a9ba-4fa4-acd8-9fb28ae1e1fd")
        );

        Ok(())
    }

    #[test]
    fn leaves_everything_empty_when_the_server_has_no_last_fm_data() -> Result<(), SubsonicError> {
        assert_eq!(parse(WITHOUT_LAST_FM)?, ArtistInfo::default());
        assert_eq!(parse(WITHOUT_INFO)?, ArtistInfo::default());

        Ok(())
    }

    #[test]
    fn skips_a_similar_artist_without_an_id() -> Result<(), SubsonicError> {
        let names: Vec<String> = parse(INVALID_SIMILAR_ARTIST)?
            .similar_artists
            .into_iter()
            .map(|artist| artist.name)
            .collect();

        assert_eq!(names, ["Real"]);

        Ok(())
    }
}
