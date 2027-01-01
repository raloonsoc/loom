use std::time::Duration;

use loom_domain::{
    Album, AlbumDetail, AlbumId, BitDepth, Bitrate, ChannelCount, CoverArtId, Hertz, Track,
    TrackFormat, TrackId, TrackOrigin,
};
use serde::Deserialize;
use serde::de::IgnoredAny;

use super::credits::{
    ClassicArtist, ContributorPayload, CreditedArtistPayload, artist_credits, contributors,
};
use super::{AlbumHeader, ReplayGainPayload, favorite, known_year, last_played, rating};
use crate::SubsonicError;

const PODCAST_MEDIA_TYPE: &str = "podcast";

#[derive(Debug, Deserialize)]
pub(crate) struct AlbumDetailPayload {
    album: AlbumDetailAlbum,
}

#[derive(Debug, Deserialize)]
pub(crate) struct SongDetailPayload {
    song: SongPayload,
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
    pub(super) id: String,
    pub(super) title: String,
    album: Option<String>,
    album_id: Option<String>,
    artist: Option<String>,
    artist_id: Option<String>,
    #[serde(default)]
    artists: Vec<CreditedArtistPayload>,
    display_artist: Option<String>,
    #[serde(default)]
    album_artists: Vec<CreditedArtistPayload>,
    display_album_artist: Option<String>,
    #[serde(default)]
    contributors: Vec<ContributorPayload>,
    #[serde(rename = "track")]
    track_number: Option<u32>,
    disc_number: Option<u32>,
    year: Option<u16>,
    genre: Option<String>,
    pub(super) duration: Option<u64>,
    cover_art: Option<String>,
    starred: Option<IgnoredAny>,
    user_rating: Option<u8>,
    #[serde(default)]
    replay_gain: Option<ReplayGainPayload>,
    suffix: Option<String>,
    bit_rate: Option<u32>,
    bit_depth: Option<u32>,
    sampling_rate: Option<u32>,
    channel_count: Option<u32>,
    played: Option<String>,
    #[serde(rename = "type")]
    media_type: Option<String>,
}

impl SongPayload {
    fn format(&self) -> TrackFormat {
        TrackFormat {
            suffix: self.suffix.clone().filter(|suffix| !suffix.is_empty()),
            bit_rate: self.bit_rate.and_then(|kbps| Bitrate::try_from(kbps).ok()),
            bit_depth: known(self.bit_depth, BitDepth::try_from),
            sample_rate: self
                .sampling_rate
                .and_then(|hertz| Hertz::try_from(hertz).ok()),
            channels: known(self.channel_count, ChannelCount::try_from),
        }
    }
}

fn origin(media_type: Option<&str>) -> TrackOrigin {
    match media_type {
        Some(PODCAST_MEDIA_TYPE) => TrackOrigin::Podcast,
        _ => TrackOrigin::Library,
    }
}

fn known<T, E>(value: Option<u32>, parse: impl FnOnce(u8) -> Result<T, E>) -> Option<T> {
    value
        .and_then(|value| u8::try_from(value).ok())
        .and_then(|value| parse(value).ok())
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

impl SongDetailPayload {
    pub(crate) fn into_track(self) -> Result<Track, SubsonicError> {
        Track::try_from(self.song)
    }
}

impl TryFrom<SongPayload> for Track {
    type Error = SubsonicError;

    fn try_from(payload: SongPayload) -> Result<Self, Self::Error> {
        let format = payload.format();
        Ok(Self {
            id: TrackId::try_from(payload.id)?,
            title: payload.title,
            album: payload.album,
            album_id: payload.album_id.map(AlbumId::try_from).transpose()?,
            artists: artist_credits(
                payload.display_artist,
                payload.artists,
                ClassicArtist {
                    name: payload.artist,
                    id: payload.artist_id,
                },
            )?,
            album_artists: artist_credits(
                payload.display_album_artist,
                payload.album_artists,
                ClassicArtist {
                    name: None,
                    id: None,
                },
            )?,
            contributors: contributors(payload.contributors)?,
            track_number: payload.track_number,
            disc_number: payload.disc_number,
            year: known_year(payload.year),
            genre: payload.genre,
            duration: payload.duration.map(Duration::from_secs),
            cover_art: payload.cover_art.map(CoverArtId::try_from).transpose()?,
            rating: rating(payload.user_rating),
            favorite: favorite(payload.starred.as_ref()),
            replay_gain: payload.replay_gain.unwrap_or_default().into(),
            format,
            last_played: last_played(payload.played.as_deref()),
            origin: origin(payload.media_type.as_deref()),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use std::error::Error;

    use loom_domain::{
        Album, AlbumDetail, AlbumId, AlbumMetadata, ArtistCredits, ArtistId, BitDepth, Bitrate,
        ChannelCount, CoverArtId, CreditedArtist, Decibels, Favorite, Hertz, Peak, Rating,
        ReplayGain, Track, TrackFormat, TrackId, TrackOrigin,
    };

    use super::AlbumDetailPayload;
    use crate::{SubsonicError, parse_response};

    const NAVIDROME: &str = include_str!("../../tests/fixtures/navidrome_get_album.json");
    const GONIC: &str = include_str!("../../tests/fixtures/gonic_get_album.json");
    const OUT_OF_RANGE_RATING: &str = r#"{"subsonic-response":{"status":"ok","version":"1.16.1","album":{"id":"al-1","name":"One","song":[{"id":"tr-1","title":"Loud","userRating":9}]}}}"#;

    const INVALID_PEAK: &str = r#"{"subsonic-response":{"status":"ok","version":"1.16.1","album":{"id":"al-1","name":"One","song":[{"id":"tr-1","title":"Loud","replayGain":{"albumGain":-3.5,"trackPeak":-1}}]}}}"#;

    const INVALID_PLAYED: &str = r#"{"subsonic-response":{"status":"ok","version":"1.16.1","album":{"id":"al-1","name":"One","played":"last tuesday","song":[{"id":"tr-1","title":"Loud","played":""}]}}}"#;

    const ZERO_FORMAT: &str = r#"{"subsonic-response":{"status":"ok","version":"1.16.1","album":{"id":"al-1","name":"One","song":[{"id":"tr-1","title":"Loud","suffix":"mp3","bitRate":0,"bitDepth":0,"samplingRate":0,"channelCount":0}]}}}"#;

    const PODCAST_AND_MUSIC: &str = r#"{"subsonic-response":{"status":"ok","version":"1.16.1","album":{"id":"al-1","name":"One","song":[{"id":"tr-1","title":"Episode","type":"podcast"},{"id":"tr-2","title":"Song","type":"music"}]}}}"#;

    fn parse(fixture: &str) -> Result<AlbumDetail, SubsonicError> {
        parse_response::<AlbumDetailPayload>(fixture)?.into_detail()
    }

    #[test]
    fn a_song_the_server_calls_a_podcast_is_not_library_music() -> Result<(), SubsonicError> {
        let origins: Vec<TrackOrigin> = parse(PODCAST_AND_MUSIC)?
            .tracks
            .into_iter()
            .map(|track| track.origin)
            .collect();

        assert_eq!(origins, [TrackOrigin::Podcast, TrackOrigin::Library]);

        Ok(())
    }

    #[test]
    fn parses_album_and_tracks_from_navidrome() -> Result<(), Box<dyn Error>> {
        let detail = parse(NAVIDROME)?;

        assert_eq!(
            detail.album,
            Album {
                id: AlbumId::try_from("al-blue")?,
                name: "Blue".to_owned(),
                artists: ArtistCredits::from(CreditedArtist {
                    id: Some(ArtistId::try_from("ar-joni-mitchell")?),
                    name: "Joni Mitchell".to_owned()
                }),
                year: Some(1971),
                genres: vec!["Folk".to_owned()],
                track_count: Some(2),
                duration: Some(Duration::from_secs(386)),
                cover_art: Some(CoverArtId::try_from("al-blue")?),
                rating: Rating::Unrated,
                favorite: Favorite::Starred,
                metadata: AlbumMetadata::default(),
                last_played: Some("2026-12-04T21:14:03Z".parse()?),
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
                    artists: ArtistCredits::from(CreditedArtist {
                        id: Some(ArtistId::try_from("ar-joni-mitchell")?),
                        name: "Joni Mitchell".to_owned()
                    }),
                    album_artists: ArtistCredits::default(),
                    contributors: Vec::new(),
                    track_number: Some(1),
                    disc_number: Some(1),
                    year: Some(1971),
                    genre: Some("Folk".to_owned()),
                    duration: Some(Duration::from_secs(203)),
                    cover_art: Some(CoverArtId::try_from("al-blue")?),
                    rating: Rating::Four,
                    favorite: Favorite::Starred,
                    replay_gain: ReplayGain {
                        track_gain: Some(Decibels::try_from(2.35)?),
                        album_gain: Some(Decibels::try_from(-6.12)?),
                        track_peak: Some(Peak::try_from(0.988)?),
                        album_peak: Some(Peak::try_from(1.0)?),
                    },
                    format: TrackFormat {
                        suffix: Some("flac".to_owned()),
                        bit_rate: Some(Bitrate::try_from(900)?),
                        bit_depth: Some(BitDepth::try_from(24)?),
                        sample_rate: Some(Hertz::try_from(96_000)?),
                        channels: Some(ChannelCount::try_from(2)?),
                    },
                    last_played: Some("2026-12-04T20:10:41Z".parse()?),
                    origin: TrackOrigin::Library,
                },
                Track {
                    id: TrackId::try_from("tr-a-case-of-you")?,
                    title: "A Case of You".to_owned(),
                    album: Some("Blue".to_owned()),
                    album_id: Some(AlbumId::try_from("al-blue")?),
                    artists: ArtistCredits::from(CreditedArtist {
                        id: Some(ArtistId::try_from("ar-joni-mitchell")?),
                        name: "Joni Mitchell".to_owned()
                    }),
                    album_artists: ArtistCredits::default(),
                    contributors: Vec::new(),
                    track_number: Some(2),
                    disc_number: Some(1),
                    year: Some(1971),
                    genre: Some("Folk".to_owned()),
                    duration: Some(Duration::from_secs(183)),
                    cover_art: Some(CoverArtId::try_from("al-blue")?),
                    rating: Rating::Unrated,
                    favorite: Favorite::Unstarred,
                    replay_gain: ReplayGain::default(),
                    format: TrackFormat {
                        suffix: Some("flac".to_owned()),
                        bit_rate: Some(Bitrate::try_from(915)?),
                        ..TrackFormat::default()
                    },
                    last_played: None,
                    origin: TrackOrigin::Library,
                },
            ]
        );

        Ok(())
    }

    #[test]
    fn a_year_of_zero_means_the_server_does_not_know_it() -> Result<(), SubsonicError> {
        let dated = parse(NAVIDROME)?;
        let undated = parse(&NAVIDROME.replace("\"year\": 1971", "\"year\": 0"))?;

        assert_eq!(dated.album.year, Some(1971));
        assert_eq!(undated.album.year, None);
        assert!(undated.tracks.iter().all(|track| track.year.is_none()));

        Ok(())
    }

    #[test]
    fn keeps_optional_album_and_track_fields_absent_when_gonic_omits_them()
    -> Result<(), SubsonicError> {
        let detail = parse(GONIC)?;

        assert_eq!(detail.album.year, None);
        assert_eq!(detail.album.genres, Vec::<String>::new());
        assert_eq!(detail.album.cover_art, None);
        assert_eq!(detail.album.favorite, Favorite::Unstarred);
        assert_eq!(detail.album.last_played, None);
        assert_eq!(detail.tracks[0].last_played, None);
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
        assert_eq!(
            detail.tracks[0].format,
            TrackFormat {
                suffix: Some("flac".to_owned()),
                bit_rate: Bitrate::try_from(1011).ok(),
                ..TrackFormat::default()
            }
        );
        assert_eq!(detail.tracks[1].format, TrackFormat::default());

        Ok(())
    }

    #[test]
    fn drops_an_invalid_peak_but_keeps_the_rest_of_the_replay_gain() -> Result<(), Box<dyn Error>> {
        let replay_gain = parse(INVALID_PEAK)?.tracks[0].replay_gain;

        assert_eq!(replay_gain.album_gain, Some(Decibels::try_from(-3.5)?));
        assert_eq!(replay_gain.track_peak, None);

        Ok(())
    }

    #[test]
    fn reads_a_zero_sample_rate_or_bit_depth_as_unknown() -> Result<(), Box<dyn Error>> {
        let format = parse(ZERO_FORMAT)?.tracks.remove(0).format;

        assert_eq!(format.sample_rate, None);
        assert_eq!(format.bit_depth, None);
        assert_eq!(format.bit_rate, None);
        assert_eq!(format.suffix.as_deref(), Some("mp3"));

        Ok(())
    }

    #[test]
    fn reads_an_unparsable_played_date_as_never_played() -> Result<(), SubsonicError> {
        let detail = parse(INVALID_PLAYED)?;

        assert_eq!(detail.album.last_played, None);
        assert_eq!(detail.tracks[0].last_played, None);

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
