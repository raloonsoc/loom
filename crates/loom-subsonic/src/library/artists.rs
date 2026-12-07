use loom_domain::{Album, Artist, ArtistDetail, ArtistId, CoverArtId};
use serde::Deserialize;
use serde::de::IgnoredAny;

use super::{AlbumHeader, favorite};
use crate::SubsonicError;

#[derive(Debug, Deserialize)]
pub(crate) struct ArtistsPayload {
    artists: Option<Artists>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ArtistDetailPayload {
    artist: ArtistWithAlbums,
}

#[derive(Debug, Deserialize)]
struct ArtistWithAlbums {
    #[serde(flatten)]
    artist: ArtistPayload,
    #[serde(default)]
    album: Vec<AlbumHeader>,
}

#[derive(Debug, Deserialize)]
struct Artists {
    #[serde(default)]
    index: Vec<ArtistIndex>,
}

#[derive(Debug, Deserialize)]
struct ArtistIndex {
    #[serde(default)]
    artist: Vec<ArtistPayload>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ArtistPayload {
    id: String,
    name: String,
    album_count: Option<u32>,
    cover_art: Option<String>,
    starred: Option<IgnoredAny>,
}

impl ArtistsPayload {
    pub(crate) fn into_artists(self) -> Result<Vec<Artist>, SubsonicError> {
        let Some(artists) = self.artists else {
            return Ok(Vec::new());
        };

        artists
            .index
            .into_iter()
            .flat_map(|index| index.artist)
            .map(Artist::try_from)
            .collect()
    }
}

impl ArtistDetailPayload {
    pub(crate) fn into_detail(self) -> Result<ArtistDetail, SubsonicError> {
        let ArtistWithAlbums { artist, album } = self.artist;

        Ok(ArtistDetail {
            artist: Artist::try_from(artist)?,
            albums: album
                .into_iter()
                .map(Album::try_from)
                .collect::<Result<_, _>>()?,
        })
    }
}

impl TryFrom<ArtistPayload> for Artist {
    type Error = SubsonicError;

    fn try_from(payload: ArtistPayload) -> Result<Self, Self::Error> {
        Ok(Self {
            id: ArtistId::try_from(payload.id)?,
            name: payload.name,
            album_count: payload.album_count,
            cover_art: payload.cover_art.map(CoverArtId::try_from).transpose()?,
            favorite: favorite(payload.starred.as_ref()),
        })
    }
}

#[cfg(test)]
mod tests {
    use loom_domain::{AlbumId, Artist, ArtistDetail, ArtistId, CoverArtId, Favorite};

    use super::{ArtistDetailPayload, ArtistsPayload};
    use crate::{SubsonicError, parse_response};

    const NAVIDROME: &str = include_str!("../../tests/fixtures/navidrome_get_artists.json");
    const GONIC: &str = include_str!("../../tests/fixtures/gonic_get_artists.json");
    const NAVIDROME_ARTIST: &str = include_str!("../../tests/fixtures/navidrome_get_artist.json");
    const GONIC_ARTIST: &str = include_str!("../../tests/fixtures/gonic_get_artist.json");
    const WITHOUT_ARTISTS: &str = r#"{"subsonic-response":{"status":"ok","version":"1.16.1"}}"#;
    const EMPTY_ARTIST_ID: &str = r#"{"subsonic-response":{"status":"ok","version":"1.16.1","artists":{"index":[{"artist":[{"id":"","name":"Nameless"}]}]}}}"#;

    fn parse(fixture: &str) -> Result<Vec<Artist>, SubsonicError> {
        parse_response::<ArtistsPayload>(fixture)?.into_artists()
    }

    #[test]
    fn flattens_artists_from_every_index_letter() -> Result<(), SubsonicError> {
        assert_eq!(
            parse(NAVIDROME)?,
            vec![
                Artist {
                    id: ArtistId::try_from("ar-abba")?,
                    name: "ABBA".to_owned(),
                    album_count: Some(18),
                    cover_art: Some(CoverArtId::try_from("ar-abba")?),
                    favorite: Favorite::Unstarred,
                },
                Artist {
                    id: ArtistId::try_from("ar-arcade-fire")?,
                    name: "Arcade Fire".to_owned(),
                    album_count: Some(5),
                    cover_art: Some(CoverArtId::try_from("ar-arcade-fire")?),
                    favorite: Favorite::Unstarred,
                },
                Artist {
                    id: ArtistId::try_from("ar-beach-house")?,
                    name: "Beach House".to_owned(),
                    album_count: Some(8),
                    cover_art: Some(CoverArtId::try_from("ar-beach-house")?),
                    favorite: Favorite::Starred,
                },
            ]
        );

        Ok(())
    }

    #[test]
    fn keeps_cover_art_absent_when_gonic_omits_it() -> Result<(), SubsonicError> {
        let artists = parse(GONIC)?;

        assert_eq!(artists.len(), 2);
        assert_eq!(artists[0].name, "Massive Attack");
        assert_eq!(
            artists[0].cover_art,
            Some(CoverArtId::try_from("artist-1")?)
        );
        assert_eq!(artists[1].name, "Mogwai");
        assert_eq!(artists[1].cover_art, None);

        Ok(())
    }

    fn parse_artist(fixture: &str) -> Result<ArtistDetail, SubsonicError> {
        parse_response::<ArtistDetailPayload>(fixture)?.into_detail()
    }

    #[test]
    fn parses_a_single_artist_with_its_cover_art() -> Result<(), SubsonicError> {
        assert_eq!(
            parse_artist(NAVIDROME_ARTIST)?.artist,
            Artist {
                id: ArtistId::try_from("ar-joni-mitchell")?,
                name: "Joni Mitchell".to_owned(),
                album_count: Some(1),
                cover_art: Some(CoverArtId::try_from("ar-joni-mitchell")?),
                favorite: Favorite::Unstarred,
            }
        );

        Ok(())
    }

    #[test]
    fn a_single_artist_without_cover_art_parses_with_none() -> Result<(), SubsonicError> {
        let artist = parse_artist(GONIC_ARTIST)?.artist;

        assert_eq!(artist.name, "Boards of Canada");
        assert_eq!(artist.cover_art, None);

        Ok(())
    }

    #[test]
    fn a_single_artist_lists_its_albums() -> Result<(), SubsonicError> {
        let albums = parse_artist(NAVIDROME_ARTIST)?.albums;

        assert_eq!(
            albums.into_iter().map(|album| album.id).collect::<Vec<_>>(),
            vec![AlbumId::try_from("al-blue")?]
        );

        Ok(())
    }

    #[test]
    fn returns_an_empty_list_when_the_artists_key_is_missing() -> Result<(), SubsonicError> {
        assert_eq!(parse(WITHOUT_ARTISTS)?, Vec::new());

        Ok(())
    }

    #[test]
    fn rejects_an_empty_artist_id() {
        assert!(matches!(
            parse(EMPTY_ARTIST_ID),
            Err(SubsonicError::InvalidId(_))
        ));
    }
}
