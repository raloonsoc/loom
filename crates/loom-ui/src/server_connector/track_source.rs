use std::sync::Arc;
use std::time::Duration;

use loom_audio::{
    BufferCapacity, ByteOffset, HttpStream, OpenedTrack, Rendition, Seekability, StreamError,
    TrackSource,
};
use loom_domain::{
    AudioCodec, AuthenticatedUrl, OpenSubsonicExtension, ServerCapabilities, StationUrl,
    StreamFormat, StreamQuality, Track, TrackOrigin,
};
use loom_subsonic::{SubsonicClient, TranscodePlan, TranscodeRequest};

const SMALLEST_OFFSET: Duration = Duration::from_secs(1);
const CONVERTED_CODECS: [AudioCodec; 1] = [StreamFormat::Mp3.codec()];

pub(super) struct SubsonicTrackSource {
    client: Arc<SubsonicClient>,
    decodable: Vec<AudioCodec>,
}

impl SubsonicTrackSource {
    pub(super) fn new(client: Arc<SubsonicClient>, decodable: Vec<AudioCodec>) -> Self {
        Self { client, decodable }
    }

    fn planned(
        &self,
        track: &Track,
        position: Duration,
        quality: StreamQuality,
        decodable: &[AudioCodec],
    ) -> Option<Result<OpenedTrack, StreamError>> {
        let request = TranscodeRequest {
            quality,
            decodable,
            offset: (position >= SMALLEST_OFFSET).then_some(position),
        };
        match self.client.transcode_plan(&track.id, &request) {
            Ok(None) => None,
            Ok(Some(TranscodePlan::DirectPlay(url))) => Some(open_stream(&url, None)),
            Ok(Some(TranscodePlan::Transcode { url, offset })) => Some(open_stream(&url, offset)),
            Ok(Some(TranscodePlan::Unplayable)) => Some(Err(StreamError::Request)),
            Err(error) => {
                tracing::warn!(%error, "transcode decision failed, streaming directly");
                None
            }
        }
    }
}

impl TrackSource for SubsonicTrackSource {
    fn original(&self, track: &Track) -> Option<AuthenticatedUrl> {
        if track.is_live() {
            return None;
        }
        self.client
            .stream_url(&track.id, StreamQuality::Original)
            .inspect_err(|error| tracing::warn!(%error, "could not build the original file URL"))
            .ok()
    }

    #[tracing::instrument(skip_all, fields(track_id = %track.id))]
    fn open(
        &self,
        track: &Track,
        position: Duration,
        quality: StreamQuality,
        rendition: Rendition,
    ) -> Result<OpenedTrack, StreamError> {
        if let TrackOrigin::Radio(station) = &track.origin {
            return open_station(station);
        }
        let converted = rendition == Rendition::Compatible || track.format.is_dolby_digital();
        let (quality, decodable) = if converted {
            (
                quality.compatible_with(track.format.bit_rate),
                CONVERTED_CODECS.as_slice(),
            )
        } else {
            (quality, self.decodable.as_slice())
        };
        if let Some(opened) = self.planned(track, position, quality, decodable) {
            return opened;
        }
        let offset = transcode_offset(self.client.capabilities(), quality, position);
        let url = match offset {
            Some(offset) => self.client.stream_url_from(&track.id, quality, offset),
            None => self.client.stream_url(&track.id, quality),
        }
        .map_err(|error| {
            tracing::error!(%error, "could not build the stream URL");
            StreamError::Request
        })?;
        open_stream(&url, offset)
    }
}

fn open_station(station: &StationUrl) -> Result<OpenedTrack, StreamError> {
    let stream = HttpStream::open_station(station, BufferCapacity::default())?;
    tracing::debug!("station stream opened");

    Ok(OpenedTrack {
        reader: Box::new(stream),
        starts_at: Duration::ZERO,
    })
}

fn open_stream(
    url: &AuthenticatedUrl,
    offset: Option<Duration>,
) -> Result<OpenedTrack, StreamError> {
    let stream = HttpStream::open(url, ByteOffset::START, BufferCapacity::default())?;
    let starts_at = stream_start(offset, stream.seekability());
    tracing::debug!(?starts_at, "track stream opened");

    Ok(OpenedTrack {
        reader: Box::new(stream),
        starts_at,
    })
}

fn transcode_offset(
    capabilities: &ServerCapabilities,
    quality: StreamQuality,
    position: Duration,
) -> Option<Duration> {
    let transcoded = quality != StreamQuality::Original;
    let supported = capabilities.supports(OpenSubsonicExtension::TranscodeOffset);
    (transcoded && supported && position >= SMALLEST_OFFSET)
        .then(|| Duration::from_secs(position.as_secs()))
}

fn stream_start(offset: Option<Duration>, seekability: Seekability) -> Duration {
    match (offset, seekability) {
        (Some(offset), Seekability::Unsupported) => offset,
        (Some(_), Seekability::Bytes { .. }) | (None, _) => Duration::ZERO,
    }
}

#[cfg(test)]
mod fake_server;

#[cfg(test)]
mod tests {
    use std::error::Error;

    use loom_domain::{ArtistCredits, Bitrate, Favorite, Rating, ReplayGain, TrackFormat, TrackId};

    use super::fake_server::FakeServer;
    use super::*;

    const TWO_MINUTES: Duration = Duration::from_secs(120);
    const FILE_LENGTH: u64 = 4_096;

    fn capped() -> StreamQuality {
        StreamQuality::Capped {
            bitrate: Bitrate::KBPS_128,
            format: StreamFormat::Mp3,
        }
    }

    fn with_transcode_offset() -> ServerCapabilities {
        ServerCapabilities::from_iter([OpenSubsonicExtension::TranscodeOffset])
    }

    #[test]
    fn reopens_a_transcoded_stream_at_the_whole_second_of_the_seek() {
        let position = TWO_MINUTES + Duration::from_millis(700);

        assert_eq!(
            transcode_offset(&with_transcode_offset(), capped(), position),
            Some(TWO_MINUTES)
        );
    }

    #[test]
    fn keeps_streaming_from_the_start_without_the_extension() {
        assert_eq!(
            transcode_offset(&ServerCapabilities::default(), capped(), TWO_MINUTES),
            None
        );
    }

    #[test]
    fn keeps_streaming_the_original_file_from_the_start() {
        assert_eq!(
            transcode_offset(
                &with_transcode_offset(),
                StreamQuality::Original,
                TWO_MINUTES
            ),
            None
        );
    }

    #[test]
    fn does_not_ask_for_an_offset_at_the_start_of_the_track() {
        assert_eq!(
            transcode_offset(
                &with_transcode_offset(),
                capped(),
                Duration::from_millis(400)
            ),
            None
        );
    }

    #[test]
    fn a_transcoded_stream_starts_at_the_requested_offset() {
        assert_eq!(
            stream_start(Some(TWO_MINUTES), Seekability::Unsupported),
            TWO_MINUTES
        );
    }

    #[test]
    fn a_file_served_untouched_ignored_the_offset_and_starts_at_zero() {
        assert_eq!(
            stream_start(
                Some(TWO_MINUTES),
                Seekability::Bytes {
                    length: FILE_LENGTH
                }
            ),
            Duration::ZERO
        );
        assert_eq!(stream_start(None, Seekability::Unsupported), Duration::ZERO);
    }

    #[test]
    fn a_dolby_file_is_requested_as_mp3_below_its_bitrate() -> TestResult {
        let server = FakeServer::start(&[])?;

        server.open(
            &track("eac3", 640)?,
            Duration::ZERO,
            StreamQuality::Original,
            Rendition::Preferred,
        )?;

        let request = server.request_to("/rest/stream")?;
        assert!(request.contains("format=mp3"), "{request}");
        assert!(request.contains("maxBitRate=320"), "{request}");
        Ok(())
    }

    #[test]
    fn a_converted_version_never_raises_the_quality_cap() -> TestResult {
        let server = FakeServer::start(&[])?;
        let opus_64 = StreamQuality::Capped {
            bitrate: Bitrate::KBPS_64,
            format: StreamFormat::Opus,
        };

        server.open(
            &track("m4a", 640)?,
            Duration::ZERO,
            opus_64,
            Rendition::Compatible,
        )?;

        let request = server.request_to("/rest/stream")?;
        assert!(request.contains("format=mp3"), "{request}");
        assert!(request.contains("maxBitRate=64"), "{request}");
        Ok(())
    }

    #[test]
    fn a_decodable_file_is_still_requested_untouched() -> TestResult {
        let server = FakeServer::start(&[])?;

        server.open(
            &track("flac", 900)?,
            Duration::ZERO,
            StreamQuality::Original,
            Rendition::Preferred,
        )?;

        let request = server.request_to("/rest/stream")?;
        assert!(request.contains("format=raw"), "{request}");
        assert!(!request.contains("maxBitRate"), "{request}");
        Ok(())
    }

    #[test]
    fn a_converted_version_is_reopened_at_the_position_of_a_seek() -> TestResult {
        let server = FakeServer::start(&["transcodeOffset"])?;

        server.open(
            &track("ac3", 448)?,
            TWO_MINUTES,
            StreamQuality::Original,
            Rendition::Preferred,
        )?;

        let request = server.request_to("/rest/stream")?;
        assert!(request.contains("timeOffset=120"), "{request}");
        assert!(request.contains("format=mp3"), "{request}");
        Ok(())
    }

    #[test]
    fn a_transcoding_server_is_told_only_mp3_can_be_played_for_a_dolby_file() -> TestResult {
        let server = FakeServer::start(&["transcoding"])?;

        server.open(
            &track("eac3", 768)?,
            Duration::ZERO,
            StreamQuality::Original,
            Rendition::Preferred,
        )?;

        let decision: String = server
            .request_to("/rest/getTranscodeDecision")?
            .split_whitespace()
            .collect();
        assert!(decision.contains(r#""audioCodecs":["mp3"]"#), "{decision}");
        assert!(decision.contains(r#""audioCodec":"mp3""#), "{decision}");
        assert!(!decision.contains("opus"), "{decision}");
        assert!(
            decision.contains(r#""maxTranscodingAudioBitrate":320000"#),
            "{decision}"
        );
        server.request_to("/rest/getTranscodeStream")?;
        Ok(())
    }

    type TestResult = Result<(), Box<dyn Error>>;

    fn track(suffix: &str, kbps: u32) -> Result<Track, Box<dyn Error>> {
        Ok(Track {
            id: TrackId::try_from("song")?,
            title: "Song".to_owned(),
            album: None,
            album_id: None,
            artists: ArtistCredits::default(),
            album_artists: ArtistCredits::default(),
            contributors: Vec::new(),
            track_number: None,
            disc_number: None,
            year: None,
            genre: None,
            duration: None,
            cover_art: None,
            favorite: Favorite::Unstarred,
            rating: Rating::Unrated,
            replay_gain: ReplayGain::default(),
            format: TrackFormat {
                suffix: Some(suffix.to_owned()),
                bit_rate: Some(Bitrate::try_from(kbps)?),
                ..TrackFormat::default()
            },
            last_played: None,
            origin: TrackOrigin::Library,
        })
    }

    #[test]
    fn the_system_player_gets_the_original_file_untouched() -> TestResult {
        let server = FakeServer::start(&[])?;

        let url = server
            .original(&track("eac3", 640)?)
            .ok_or("a library track has an original file")?;

        assert!(url.expose().contains("format=raw"));
        assert!(!url.expose().contains("maxBitRate"));
        Ok(())
    }
}
