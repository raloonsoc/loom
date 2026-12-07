use std::time::Duration;

use loom_domain::{Album, AlbumDetail, AlbumId, ArtistId, CoverArtId, Rating, Track, TrackId};
use serde::Deserialize;
use serde::de::IgnoredAny;

use super::{AlbumHeader, favorite};
use crate::SubsonicError;

#[derive(Debug, Deserialize)]
pub(crate) struct AlbumDetailPayload {
    album: AlbumDetailAlbum,
}

#[derive(Debug, Deserialize)]
struct AlbumDetailAlbum {
    #[serde(flatten)]
    header: AlbumHeader,
    #[serde(default)]
    song: Vec<SongPayload>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SongPayload {
    id: String,
    title: String,
    album: Option<String>,
    album_id: Option<String>,
    artist: Option<String>,
    artist_id: Option<String>,
    #[serde(rename = "track")]
    track_number: Option<u32>,
    disc_number: Option<u32>,
    year: Option<u16>,
    genre: Option<String>,
    duration: Option<u64>,
    cover_art: Option<String>,
    starred: Option<IgnoredAny>,
    user_rating: Option<u8>,
}

impl AlbumDetailPayload {
    pub(crate) fn into_detail(self) -> Result<AlbumDetail, SubsonicError> {
        let AlbumDetailAlbum { header, song } = self.album;
        let album = Album::try_from(header)?;
        let tracks = song
            .into_iter()
            .map(Track::try_from)
            .collect::<Result<Vec<_>, _>>()?;

        Ok(AlbumDetail { album, tracks })
    }
}

fn rating(stars: Option<u8>) -> Rating {
    let Some(stars) = stars else {
        return Rating::Unrated;
    };
    Rating::try_from(stars).unwrap_or_else(|error| {
        tracing::warn!(%error, "ignoring an invalid rating from the server");
        Rating::Unrated
    })
}

impl TryFrom<SongPayload> for Track {
    type Error = SubsonicError;

    fn try_from(payload: SongPayload) -> Result<Self, Self::Error> {
        Ok(Self {
            id: TrackId::try_from(payload.id)?,
            title: payload.title,
            album: payload.album,
            album_id: payload.album_id.map(AlbumId::try_from).transpose()?,
            artist: payload.artist,
            artist_id: payload.artist_id.map(ArtistId::try_from).transpose()?,
            track_number: payload.track_number,
            disc_number: payload.disc_number,
            year: payload.year,
            genre: payload.genre,
            duration: payload.duration.map(Duration::from_secs),
            cover_art: payload.cover_art.map(CoverArtId::try_from).transpose()?,
            rating: rating(payload.user_rating),
            favorite: favorite(payload.starred.as_ref()),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use loom_domain::{
        Album, AlbumDetail, AlbumId, ArtistId, CoverArtId, Favorite, Rating, Track, TrackId,
    };

    use super::AlbumDetailPayload;
    use crate::{SubsonicError, parse_response};

    const NAVIDROME: &str = include_str!("../../tests/fixtures/navidrome_get_album.json");
    const GONIC: &str = include_str!("../../tests/fixtures/gonic_get_album.json");
    const OUT_OF_RANGE_RATING: &str = r#"{"subsonic-response":{"status":"ok","version":"1.16.1","album":{"id":"al-1","name":"One","song":[{"id":"tr-1","title":"Loud","userRating":9}]}}}"#;

    fn parse(fixture: &str) -> Result<AlbumDetail, SubsonicError> {
        parse_response::<AlbumDetailPayload>(fixture)?.into_detail()
    }

    #[test]
    fn parses_album_and_tracks_from_navidrome() -> Result<(), SubsonicError> {
        let detail = parse(NAVIDROME)?;

        assert_eq!(
            detail.album,
            Album {
                id: AlbumId::try_from("al-blue")?,
                name: "Blue".to_owned(),
                artist: Some("Joni Mitchell".to_owned()),
                artist_id: Some(ArtistId::try_from("ar-joni-mitchell")?),
                year: Some(1971),
                genre: Some("Folk".to_owned()),
                track_count: Some(2),
                duration: Some(Duration::from_secs(386)),
                cover_art: Some(CoverArtId::try_from("al-blue")?),
                favorite: Favorite::Starred,
            }
        );
        assert_eq!(
            detail.tracks,
            vec![
                Track {
                    id: TrackId::try_from("tr-all-i-want")?,
                    title: "All I Want".to_owned(),
                    album: Some("Blue".to_owned()),
                    album_id: Some(AlbumId::try_from("al-blue")?),
                    artist: Some("Joni Mitchell".to_owned()),
                    artist_id: Some(ArtistId::try_from("ar-joni-mitchell")?),
                    track_number: Some(1),
                    disc_number: Some(1),
                    year: Some(1971),
                    genre: Some("Folk".to_owned()),
                    duration: Some(Duration::from_secs(203)),
                    cover_art: Some(CoverArtId::try_from("al-blue")?),
                    rating: Rating::Four,
                    favorite: Favorite::Starred,
                },
                Track {
                    id: TrackId::try_from("tr-a-case-of-you")?,
                    title: "A Case of You".to_owned(),
                    album: Some("Blue".to_owned()),
                    album_id: Some(AlbumId::try_from("al-blue")?),
                    artist: Some("Joni Mitchell".to_owned()),
                    artist_id: Some(ArtistId::try_from("ar-joni-mitchell")?),
                    track_number: Some(2),
                    disc_number: Some(1),
                    year: Some(1971),
                    genre: Some("Folk".to_owned()),
                    duration: Some(Duration::from_secs(183)),
                    cover_art: Some(CoverArtId::try_from("al-blue")?),
                    rating: Rating::Unrated,
                    favorite: Favorite::Unstarred,
                },
            ]
        );

        Ok(())
    }

    #[test]
    fn keeps_optional_album_and_track_fields_absent_when_gonic_omits_them()
    -> Result<(), SubsonicError> {
        let detail = parse(GONIC)?;

        assert_eq!(detail.album.year, None);
        assert_eq!(detail.album.genre, None);
        assert_eq!(detail.album.cover_art, None);
        assert_eq!(detail.album.favorite, Favorite::Unstarred);
        assert_eq!(detail.tracks[0].favorite, Favorite::Unstarred);
        assert_eq!(detail.tracks.len(), 2);
        assert_eq!(detail.tracks[0].track_number, None);
        assert_eq!(detail.tracks[0].disc_number, None);
        assert_eq!(detail.tracks[0].year, None);
        assert_eq!(detail.tracks[0].genre, None);
        assert_eq!(detail.tracks[0].cover_art, None);
        assert_eq!(
            detail.tracks[0].album_id,
            Some(AlbumId::try_from("album-10")?)
        );
        assert_eq!(detail.tracks[0].duration, Some(Duration::from_secs(382)));

        Ok(())
    }

    #[test]
    fn reads_a_rating_outside_one_to_five_as_unrated() -> Result<(), SubsonicError> {
        assert_eq!(
            parse(OUT_OF_RANGE_RATING)?.tracks[0].rating,
            Rating::Unrated
        );

        Ok(())
    }
}
