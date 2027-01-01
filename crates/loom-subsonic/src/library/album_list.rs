use std::time::Duration;

use loom_domain::{Album, AlbumId, AlbumMetadata, CoverArtId};
use serde::Deserialize;
use serde::de::IgnoredAny;

use super::album_metadata::{AlbumMetadataPayload, NamePayload, genres};
use super::credits::{ClassicArtist, CreditedArtistPayload, artist_credits};
use super::{favorite, known_year, last_played, rating};
use crate::SubsonicError;

#[derive(Debug, Deserialize)]
pub(crate) struct AlbumListPayload {
    #[serde(rename = "albumList2")]
    list: Option<AlbumList>,
}

#[derive(Debug, Deserialize)]
struct AlbumList {
    #[serde(default)]
    album: Vec<AlbumHeader>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AlbumHeader {
    id: String,
    name: String,
    artist: Option<String>,
    artist_id: Option<String>,
    #[serde(default)]
    artists: Vec<CreditedArtistPayload>,
    display_artist: Option<String>,
    year: Option<u16>,
    genre: Option<String>,
    #[serde(default)]
    genres: Vec<NamePayload>,
    song_count: Option<u32>,
    duration: Option<u64>,
    cover_art: Option<String>,
    starred: Option<IgnoredAny>,
    user_rating: Option<u8>,
    played: Option<String>,
    #[serde(flatten)]
    metadata: AlbumMetadataPayload,
}

impl AlbumListPayload {
    pub(crate) fn into_albums(self) -> Result<Vec<Album>, SubsonicError> {
        let Some(list) = self.list else {
            return Ok(Vec::new());
        };

        list.album.into_iter().map(Album::try_from).collect()
    }
}

impl TryFrom<AlbumHeader> for Album {
    type Error = SubsonicError;

    fn try_from(header: AlbumHeader) -> Result<Self, Self::Error> {
        Ok(Self {
            id: AlbumId::try_from(header.id)?,
            name: header.name,
            artists: artist_credits(
                header.display_artist,
                header.artists,
                ClassicArtist {
                    name: header.artist,
                    id: header.artist_id,
                },
            )?,
            year: known_year(header.year),
            genres: genres(header.genres, header.genre),
            track_count: header.song_count,
            duration: header.duration.map(Duration::from_secs),
            cover_art: header.cover_art.map(CoverArtId::try_from).transpose()?,
            rating: rating(header.user_rating),
            favorite: favorite(header.starred.as_ref()),
            last_played: last_played(header.played.as_deref()),
            metadata: AlbumMetadata::from(header.metadata),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::time::Duration;

    use loom_domain::{
        Album, AlbumId, AlbumMetadata, ArtistCredits, ArtistId, CoverArtId, CreditedArtist,
        Favorite, Rating,
    };

    use super::AlbumListPayload;
    use crate::{SubsonicError, parse_response};

    const NAVIDROME: &str = include_str!("../../tests/fixtures/navidrome_album_list2.json");
    const GONIC: &str = include_str!("../../tests/fixtures/gonic_album_list2.json");
    const WITHOUT_ALBUM_KEY: &str =
        include_str!("../../tests/fixtures/gonic_album_list2_without_album_key.json");
    const WITHOUT_ALBUM_LIST: &str = r#"{"subsonic-response":{"status":"ok","version":"1.16.1"}}"#;

    fn parse(fixture: &str) -> Result<Vec<Album>, SubsonicError> {
        parse_response::<AlbumListPayload>(fixture)?.into_albums()
    }

    #[test]
    fn parses_every_field_from_a_navidrome_album_list() -> Result<(), Box<dyn Error>> {
        assert_eq!(
            parse(NAVIDROME)?,
            vec![
                Album {
                    id: AlbumId::try_from("al-blue")?,
                    name: "Blue".to_owned(),
                    artists: ArtistCredits::from(CreditedArtist {
                        id: Some(ArtistId::try_from("ar-joni-mitchell")?),
                        name: "Joni Mitchell".to_owned()
                    }),
                    year: Some(1971),
                    genres: vec!["Folk".to_owned()],
                    track_count: Some(10),
                    duration: Some(Duration::from_secs(2565)),
                    cover_art: Some(CoverArtId::try_from("al-blue")?),
                    rating: Rating::Unrated,
                    favorite: Favorite::Unstarred,
                    metadata: AlbumMetadata::default(),
                    last_played: Some("2026-12-04T21:14:03.123456789Z".parse()?),
                },
                Album {
                    id: AlbumId::try_from("al-funeral")?,
                    name: "Funeral".to_owned(),
                    artists: ArtistCredits::from(CreditedArtist {
                        id: Some(ArtistId::try_from("ar-arcade-fire")?),
                        name: "Arcade Fire".to_owned()
                    }),
                    year: Some(2004),
                    genres: vec!["Indie Rock".to_owned()],
                    track_count: Some(13),
                    duration: Some(Duration::from_secs(2948)),
                    cover_art: Some(CoverArtId::try_from("al-funeral")?),
                    rating: Rating::Unrated,
                    favorite: Favorite::Unstarred,
                    metadata: AlbumMetadata::default(),
                    last_played: None,
                },
            ]
        );

        Ok(())
    }

    #[test]
    fn keeps_optional_fields_absent_when_gonic_omits_them() -> Result<(), SubsonicError> {
        let albums = parse(GONIC)?;

        assert_eq!(albums.len(), 2);
        assert_eq!(albums[0].year, None);
        assert_eq!(albums[0].genres, Vec::<String>::new());
        assert_eq!(albums[0].cover_art, None);
        assert_eq!(albums[0].last_played, None);
        assert_eq!(
            albums[0].artists.primary_id().cloned(),
            Some(ArtistId::try_from("artist-1")?)
        );
        assert_eq!(albums[1].artists.primary_id(), None);
        assert_eq!(albums[1].track_count, Some(2));
        assert_eq!(albums[1].duration, Some(Duration::from_secs(420)));

        Ok(())
    }

    #[test]
    fn reads_the_user_rating_of_an_album() -> Result<(), SubsonicError> {
        let rated = r#"{"subsonic-response":{"status":"ok","version":"1.16.1","albumList2":{"album":[{"id":"al-blue","name":"Blue","userRating":4},{"id":"al-funeral","name":"Funeral"}]}}}"#;

        let ratings = parse(rated)?
            .into_iter()
            .map(|album| album.rating)
            .collect::<Vec<_>>();

        assert_eq!(ratings, [Rating::Four, Rating::Unrated]);
        Ok(())
    }

    #[test]
    fn returns_an_empty_list_when_the_album_key_is_missing() -> Result<(), SubsonicError> {
        assert_eq!(parse(WITHOUT_ALBUM_KEY)?, Vec::new());

        Ok(())
    }

    #[test]
    fn returns_an_empty_list_when_the_album_list_key_is_missing() -> Result<(), SubsonicError> {
        assert_eq!(parse(WITHOUT_ALBUM_LIST)?, Vec::new());

        Ok(())
    }
}
