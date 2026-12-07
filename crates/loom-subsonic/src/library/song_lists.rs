use loom_domain::Track;
use serde::Deserialize;

use super::SongPayload;
use crate::SubsonicError;

#[derive(Debug, Deserialize)]
struct SongList {
    #[serde(default)]
    song: Vec<SongPayload>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct RandomSongsPayload {
    #[serde(rename = "randomSongs")]
    list: Option<SongList>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct SimilarSongsPayload {
    #[serde(rename = "similarSongs")]
    list: Option<SongList>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ArtistSimilarSongsPayload {
    #[serde(rename = "similarSongs2")]
    list: Option<SongList>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct TopSongsPayload {
    #[serde(rename = "topSongs")]
    list: Option<SongList>,
}

fn into_tracks(list: Option<SongList>) -> Result<Vec<Track>, SubsonicError> {
    let Some(list) = list else {
        return Ok(Vec::new());
    };

    list.song.into_iter().map(Track::try_from).collect()
}

impl RandomSongsPayload {
    pub(crate) fn into_tracks(self) -> Result<Vec<Track>, SubsonicError> {
        into_tracks(self.list)
    }
}

impl SimilarSongsPayload {
    pub(crate) fn into_tracks(self) -> Result<Vec<Track>, SubsonicError> {
        into_tracks(self.list)
    }
}

impl ArtistSimilarSongsPayload {
    pub(crate) fn into_tracks(self) -> Result<Vec<Track>, SubsonicError> {
        into_tracks(self.list)
    }
}

impl TopSongsPayload {
    pub(crate) fn into_tracks(self) -> Result<Vec<Track>, SubsonicError> {
        into_tracks(self.list)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use loom_domain::{
        AlbumId, ArtistCredits, ArtistId, Bitrate, CoverArtId, CreditedArtist, Favorite, Rating,
        ReplayGain, Track, TrackFormat, TrackId, TrackOrigin,
    };

    use super::{
        ArtistSimilarSongsPayload, RandomSongsPayload, SimilarSongsPayload, TopSongsPayload,
    };
    use crate::{SubsonicError, parse_response};

    const RANDOM: &str = include_str!("../../tests/fixtures/navidrome_get_random_songs.json");
    const SIMILAR: &str = include_str!("../../tests/fixtures/navidrome_get_similar_songs.json");
    const ARTIST_SIMILAR: &str =
        include_str!("../../tests/fixtures/navidrome_get_similar_songs2.json");
    const ARTIST_SIMILAR_WITHOUT_KEY: &str =
        include_str!("../../tests/fixtures/navidrome_get_similar_songs2_without_key.json");
    const TOP: &str = include_str!("../../tests/fixtures/navidrome_get_top_songs.json");
    const TOP_WITHOUT_SONG_KEY: &str =
        include_str!("../../tests/fixtures/navidrome_get_top_songs_without_song_key.json");
    const EMPTY_RESPONSE: &str = r#"{"subsonic-response":{"status":"ok","version":"1.16.1"}}"#;

    fn titles(tracks: &[Track]) -> Vec<&str> {
        tracks.iter().map(|track| track.title.as_str()).collect()
    }

    #[test]
    fn parses_every_field_of_random_songs() -> Result<(), SubsonicError> {
        let tracks = parse_response::<RandomSongsPayload>(RANDOM)?.into_tracks()?;

        assert_eq!(titles(&tracks), ["All I Want", "Wake Up"]);
        assert_eq!(
            tracks[1],
            Track {
                id: TrackId::try_from("tr-wake-up")?,
                title: "Wake Up".to_owned(),
                album: Some("Funeral".to_owned()),
                album_id: Some(AlbumId::try_from("al-funeral")?),
                artists: ArtistCredits::from(CreditedArtist {
                    id: Some(ArtistId::try_from("ar-arcade-fire")?),
                    name: "Arcade Fire".to_owned()
                }),
                album_artists: ArtistCredits::default(),
                contributors: Vec::new(),
                track_number: Some(7),
                disc_number: Some(1),
                year: Some(2004),
                genre: Some("Indie Rock".to_owned()),
                duration: Some(Duration::from_secs(335)),
                cover_art: Some(CoverArtId::try_from("al-funeral")?),
                rating: Rating::Unrated,
                favorite: Favorite::Unstarred,
                replay_gain: ReplayGain::default(),
                format: TrackFormat {
                    suffix: Some("flac".to_owned()),
                    bit_rate: Bitrate::try_from(900).ok(),
                    ..TrackFormat::default()
                },
                last_played: None,
                origin: TrackOrigin::Library,
            }
        );

        Ok(())
    }

    #[test]
    fn parses_similar_songs_of_a_track() -> Result<(), SubsonicError> {
        let tracks = parse_response::<SimilarSongsPayload>(SIMILAR)?.into_tracks()?;

        assert_eq!(titles(&tracks), ["Wake Up", "A Case of You"]);

        Ok(())
    }

    #[test]
    fn parses_similar_songs_of_an_artist() -> Result<(), SubsonicError> {
        let tracks = parse_response::<ArtistSimilarSongsPayload>(ARTIST_SIMILAR)?.into_tracks()?;

        assert_eq!(titles(&tracks), ["Wake Up"]);

        Ok(())
    }

    #[test]
    fn parses_top_songs() -> Result<(), SubsonicError> {
        let tracks = parse_response::<TopSongsPayload>(TOP)?.into_tracks()?;

        assert_eq!(titles(&tracks), ["All I Want", "A Case of You"]);

        Ok(())
    }

    #[test]
    fn returns_no_artist_similar_songs_when_navidrome_omits_the_key() -> Result<(), SubsonicError> {
        let tracks = parse_response::<ArtistSimilarSongsPayload>(ARTIST_SIMILAR_WITHOUT_KEY)?
            .into_tracks()?;

        assert_eq!(tracks, Vec::new());

        Ok(())
    }

    #[test]
    fn returns_no_top_songs_when_the_song_key_is_missing() -> Result<(), SubsonicError> {
        let tracks = parse_response::<TopSongsPayload>(TOP_WITHOUT_SONG_KEY)?.into_tracks()?;

        assert_eq!(tracks, Vec::new());

        Ok(())
    }

    #[test]
    fn returns_no_songs_when_any_list_key_is_missing() -> Result<(), SubsonicError> {
        assert_eq!(
            parse_response::<RandomSongsPayload>(EMPTY_RESPONSE)?.into_tracks()?,
            Vec::new()
        );
        assert_eq!(
            parse_response::<SimilarSongsPayload>(EMPTY_RESPONSE)?.into_tracks()?,
            Vec::new()
        );
        assert_eq!(
            parse_response::<TopSongsPayload>(EMPTY_RESPONSE)?.into_tracks()?,
            Vec::new()
        );

        Ok(())
    }
}
