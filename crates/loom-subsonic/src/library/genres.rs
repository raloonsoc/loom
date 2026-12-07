use loom_domain::Genre;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub(crate) struct GenresPayload {
    genres: Option<Genres>,
}

#[derive(Debug, Deserialize)]
struct Genres {
    #[serde(default)]
    genre: Vec<GenrePayload>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GenrePayload {
    value: String,
    album_count: Option<u32>,
    song_count: Option<u32>,
}

impl GenresPayload {
    pub(crate) fn into_genres(self) -> Vec<Genre> {
        let Some(genres) = self.genres else {
            return Vec::new();
        };

        genres.genre.into_iter().map(Genre::from).collect()
    }
}

impl From<GenrePayload> for Genre {
    fn from(payload: GenrePayload) -> Self {
        Self {
            name: payload.value,
            album_count: payload.album_count,
            track_count: payload.song_count,
        }
    }
}

#[cfg(test)]
mod tests {
    use loom_domain::Genre;

    use super::GenresPayload;
    use crate::{SubsonicError, parse_response};

    const NAVIDROME: &str = include_str!("../../tests/fixtures/navidrome_get_genres.json");
    const GONIC: &str = include_str!("../../tests/fixtures/gonic_get_genres.json");
    const WITHOUT_GENRE_KEY: &str =
        include_str!("../../tests/fixtures/gonic_get_genres_without_genre_key.json");
    const WITHOUT_GENRES: &str = r#"{"subsonic-response":{"status":"ok","version":"1.16.1"}}"#;

    fn parse(fixture: &str) -> Result<Vec<Genre>, SubsonicError> {
        Ok(parse_response::<GenresPayload>(fixture)?.into_genres())
    }

    #[test]
    fn parses_names_and_counts_from_navidrome_genres() -> Result<(), SubsonicError> {
        assert_eq!(
            parse(NAVIDROME)?,
            vec![
                Genre {
                    name: "Folk".to_owned(),
                    album_count: Some(4),
                    track_count: Some(42),
                },
                Genre {
                    name: "Indie Rock".to_owned(),
                    album_count: Some(1),
                    track_count: Some(13),
                },
            ]
        );

        Ok(())
    }

    #[test]
    fn keeps_counts_absent_when_gonic_omits_them() -> Result<(), SubsonicError> {
        assert_eq!(
            parse(GONIC)?,
            vec![Genre {
                name: "Jazz".to_owned(),
                album_count: None,
                track_count: None,
            }]
        );

        Ok(())
    }

    #[test]
    fn returns_no_genres_when_the_genre_key_is_missing() -> Result<(), SubsonicError> {
        assert_eq!(parse(WITHOUT_GENRE_KEY)?, Vec::new());

        Ok(())
    }

    #[test]
    fn returns_no_genres_when_the_genres_key_is_missing() -> Result<(), SubsonicError> {
        assert_eq!(parse(WITHOUT_GENRES)?, Vec::new());

        Ok(())
    }
}
