use std::sync::Arc;
use std::time::Duration;

use loom_audio::{
    BufferCapacity, ByteOffset, HttpStream, OpenedTrack, Seekability, StreamError, TrackSource,
};
use loom_domain::{
    AudioCodec, AuthenticatedUrl, OpenSubsonicExtension, ServerCapabilities, StationUrl,
    StreamQuality, Track, TrackOrigin,
};
use loom_subsonic::{SubsonicClient, TranscodePlan, TranscodeRequest};

const SMALLEST_OFFSET: Duration = Duration::from_secs(1);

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
    ) -> Option<Result<OpenedTrack, StreamError>> {
        let request = TranscodeRequest {
            quality,
            decodable: &self.decodable,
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
    #[tracing::instrument(skip_all, fields(track_id = %track.id))]
    fn open(
        &self,
        track: &Track,
        position: Duration,
        quality: StreamQuality,
    ) -> Result<OpenedTrack, StreamError> {
        if let TrackOrigin::Radio(station) = &track.origin {
            return open_station(station);
        }
        if let Some(opened) = self.planned(track, position, quality) {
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
mod tests {
    use loom_domain::{Bitrate, StreamFormat};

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
}
