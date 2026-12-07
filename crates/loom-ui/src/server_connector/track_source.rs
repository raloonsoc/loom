use std::sync::Arc;
use std::time::Duration;

use loom_audio::{BufferCapacity, ByteOffset, HttpStream, OpenedTrack, StreamError, TrackSource};
use loom_domain::{StreamQuality, Track};
use loom_subsonic::SubsonicClient;

pub(super) struct SubsonicTrackSource {
    client: Arc<SubsonicClient>,
}

impl SubsonicTrackSource {
    pub(super) fn new(client: Arc<SubsonicClient>) -> Self {
        Self { client }
    }
}

impl TrackSource for SubsonicTrackSource {
    #[tracing::instrument(skip_all, fields(track_id = %track.id))]
    fn open(
        &self,
        track: &Track,
        _position: Duration,
        quality: StreamQuality,
    ) -> Result<OpenedTrack, StreamError> {
        let url = self
            .client
            .stream_url(&track.id, quality)
            .map_err(|error| {
                tracing::error!(%error, "could not build the stream URL");
                StreamError::Request
            })?;
        let stream = HttpStream::open(&url, ByteOffset::START, BufferCapacity::default())?;

        Ok(OpenedTrack {
            reader: Box::new(stream),
            starts_at: Duration::ZERO,
        })
    }
}
