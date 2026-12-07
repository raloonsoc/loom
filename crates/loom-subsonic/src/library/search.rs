use loom_domain::{Album, Artist, LibraryItems, Track};
use serde::Deserialize;

use super::{AlbumHeader, ArtistPayload, SongPayload};
use crate::SubsonicError;

#[derive(Debug, Deserialize)]
pub(crate) struct SearchPayload {
    #[serde(rename = "searchResult3")]
    result: Option<SearchResult>,
}

#[derive(Debug, Deserialize)]
struct SearchResult {
    artist: Option<Vec<ArtistPayload>>,
    album: Option<Vec<AlbumHeader>>,
    song: Option<Vec<SongPayload>>,
}

impl SearchPayload {
    pub(crate) fn into_items(self) -> Result<LibraryItems, SubsonicError> {
        let Some(result) = self.result else {
            return Ok(LibraryItems::default());
        };

        Ok(LibraryItems {
            artists: result
                .artist
                .unwrap_or_default()
                .into_iter()
                .map(Artist::try_from)
                .collect::<Result<_, _>>()?,
            albums: result
                .album
                .unwrap_or_default()
                .into_iter()
                .map(Album::try_from)
                .collect::<Result<_, _>>()?,
            tracks: result
                .song
                .unwrap_or_default()
                .into_iter()
                .map(Track::try_from)
                .collect::<Result<_, _>>()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use loom_domain::{AlbumId, ArtistId, Favorite, LibraryItems, TrackId};

    use super::SearchPayload;
    use crate::{SubsonicError, parse_response};

    const NAVIDROME: &str = include_str!("../../tests/fixtures/navidrome_search3.json");
    const GONIC_WITHOUT_SONG: &str =
        include_str!("../../tests/fixtures/gonic_search3_without_song.json");
    const NAVIDROME_NULL_GROUPS: &str =
        include_str!("../../tests/fixtures/navidrome_search3_null_groups.json");
    const WITHOUT_RESULT: &str = r#"{"subsonic-response":{"status":"ok","version":"1.16.1"}}"#;

    fn parse(fixture: &str) -> Result<LibraryItems, SubsonicError> {
        parse_response::<SearchPayload>(fixture)?.into_items()
    }

    #[test]
    fn parses_artists_albums_and_tracks_from_navidrome() -> Result<(), SubsonicError> {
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
        assert_eq!(items.albums[0].favorite, Favorite::Starred);
        assert_eq!(
            items
                .tracks
                .iter()
                .map(|track| &track.id)
                .collect::<Vec<_>>(),
            vec![&TrackId::try_from("tr-a-case-of-you")?]
        );

        Ok(())
    }

    #[test]
    fn a_gonic_result_without_songs_has_an_empty_track_list() -> Result<(), SubsonicError> {
        let items = parse(GONIC_WITHOUT_SONG)?;

        assert_eq!(items.artists.len(), 1);
        assert_eq!(items.albums.len(), 1);
        assert_eq!(items.tracks, Vec::new());

        Ok(())
    }

    #[test]
    fn navidrome_null_groups_parse_as_empty_lists() -> Result<(), SubsonicError> {
        let items = parse(NAVIDROME_NULL_GROUPS)?;

        assert_eq!(items.artists, Vec::new());
        assert_eq!(items.albums, Vec::new());
        assert_eq!(items.tracks.len(), 1);

        Ok(())
    }

    #[test]
    fn a_response_without_a_search_result_is_empty() -> Result<(), SubsonicError> {
        assert_eq!(parse(WITHOUT_RESULT)?, LibraryItems::default());

        Ok(())
    }
}
