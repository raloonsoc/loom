use std::time::Duration;

use loom_domain::{Album, AlbumId, ArtistId, CoverArtId};
use serde::Deserialize;
use serde::de::IgnoredAny;

use super::favorite;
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
    year: Option<u16>,
    genre: Option<String>,
    song_count: Option<u32>,
    duration: Option<u64>,
    cover_art: Option<String>,
    starred: Option<IgnoredAny>,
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
            artist: header.artist,
            artist_id: header.artist_id.map(ArtistId::try_from).transpose()?,
            year: header.year,
            genre: header.genre,
            track_count: header.song_count,
            duration: header.duration.map(Duration::from_secs),
            cover_art: header.cover_art.map(CoverArtId::try_from).transpose()?,
            favorite: favorite(header.starred.as_ref()),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use loom_domain::{Album, AlbumId, ArtistId, CoverArtId, Favorite};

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
    fn parses_every_field_from_a_navidrome_album_list() -> Result<(), SubsonicError> {
        assert_eq!(
            parse(NAVIDROME)?,
            vec![
                Album {
                    id: AlbumId::try_from("al-blue")?,
                    name: "Blue".to_owned(),
                    artist: Some("Joni Mitchell".to_owned()),
                    artist_id: Some(ArtistId::try_from("ar-joni-mitchell")?),
                    year: Some(1971),
                    genre: Some("Folk".to_owned()),
                    track_count: Some(10),
                    duration: Some(Duration::from_secs(2565)),
                    cover_art: Some(CoverArtId::try_from("al-blue")?),
                    favorite: Favorite::Unstarred,
                },
                Album {
                    id: AlbumId::try_from("al-funeral")?,
                    name: "Funeral".to_owned(),
                    artist: Some("Arcade Fire".to_owned()),
                    artist_id: Some(ArtistId::try_from("ar-arcade-fire")?),
                    year: Some(2004),
                    genre: Some("Indie Rock".to_owned()),
                    track_count: Some(13),
                    duration: Some(Duration::from_secs(2948)),
                    cover_art: Some(CoverArtId::try_from("al-funeral")?),
                    favorite: Favorite::Unstarred,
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
        assert_eq!(albums[0].genre, None);
        assert_eq!(albums[0].cover_art, None);
        assert_eq!(albums[0].artist_id, Some(ArtistId::try_from("artist-1")?));
        assert_eq!(albums[1].artist_id, None);
        assert_eq!(albums[1].track_count, Some(2));
        assert_eq!(albums[1].duration, Some(Duration::from_secs(420)));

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
