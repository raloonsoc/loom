use loom_domain::{Album, Artist, Favorite, LibraryItems, Track};
use serde::Deserialize;

use super::{AlbumHeader, ArtistPayload, SongPayload};
use crate::SubsonicError;

#[derive(Debug, Deserialize)]
pub(crate) struct StarredPayload {
    #[serde(rename = "starred2")]
    starred: Option<Starred>,
}

#[derive(Debug, Deserialize)]
struct Starred {
    #[serde(default)]
    artist: Vec<ArtistPayload>,
    #[serde(default)]
    album: Vec<AlbumHeader>,
    #[serde(default)]
    song: Vec<SongPayload>,
}

impl StarredPayload {
    pub(crate) fn into_items(self) -> Result<LibraryItems, SubsonicError> {
        let Some(starred) = self.starred else {
            return Ok(LibraryItems::default());
        };

        Ok(LibraryItems {
            artists: starred
                .artist
                .into_iter()
                .map(|payload| {
                    Artist::try_from(payload).map(|artist| Artist {
                        favorite: Favorite::Starred,
                        ..artist
                    })
                })
                .collect::<Result<_, _>>()?,
            albums: starred
                .album
                .into_iter()
                .map(|header| {
                    Album::try_from(header).map(|album| Album {
                        favorite: Favorite::Starred,
                        ..album
                    })
                })
                .collect::<Result<_, _>>()?,
            tracks: starred
                .song
                .into_iter()
                .map(|song| {
                    Track::try_from(song).map(|track| Track {
                        favorite: Favorite::Starred,
                        ..track
                    })
                })
                .collect::<Result<_, _>>()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use loom_domain::{AlbumId, ArtistId, Favorite, LibraryItems, TrackId};

    use super::StarredPayload;
    use crate::{SubsonicError, parse_response};

    const NAVIDROME: &str = include_str!("../../tests/fixtures/navidrome_get_starred2.json");
    const GONIC_ALBUMS_ONLY: &str =
        include_str!("../../tests/fixtures/gonic_get_starred2_albums_only.json");
    const WITHOUT_STARRED: &str = r#"{"subsonic-response":{"status":"ok","version":"1.16.1"}}"#;

    fn parse(fixture: &str) -> Result<LibraryItems, SubsonicError> {
        parse_response::<StarredPayload>(fixture)?.into_items()
    }

    #[test]
    fn parses_starred_artists_albums_and_tracks_from_navidrome() -> Result<(), SubsonicError> {
        let items = parse(NAVIDROME)?;

        assert_eq!(
            items
                .artists
                .iter()
                .map(|artist| &artist.id)
                .collect::<Vec<_>>(),
            vec![&ArtistId::try_from("ar-joni-mitchell")?]
        );
        assert_eq!(
            items
                .albums
                .iter()
                .map(|album| &album.id)
                .collect::<Vec<_>>(),
            vec![&AlbumId::try_from("al-blue")?]
        );
        assert_eq!(
            items
                .tracks
                .iter()
                .map(|track| &track.id)
                .collect::<Vec<_>>(),
            vec![&TrackId::try_from("tr-a-case-of-you")?]
        );
        assert_eq!(items.tracks[0].favorite, Favorite::Starred);
        assert_eq!(items.artists[0].favorite, Favorite::Starred);

        Ok(())
    }

    #[test]
    fn albums_without_songs_or_artists_parse_as_starred() -> Result<(), SubsonicError> {
        let items = parse(GONIC_ALBUMS_ONLY)?;

        assert_eq!(items.artists, Vec::new());
        assert_eq!(items.tracks, Vec::new());
        assert_eq!(
            items
                .albums
                .iter()
                .map(|album| album.favorite)
                .collect::<Vec<_>>(),
            vec![Favorite::Starred, Favorite::Starred]
        );

        Ok(())
    }

    #[test]
    fn a_response_without_starred_items_is_empty() -> Result<(), SubsonicError> {
        assert_eq!(parse(WITHOUT_STARRED)?, LibraryItems::default());

        Ok(())
    }
}
