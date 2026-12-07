use std::num::NonZeroU32;
use std::time::Duration;

use loom_domain::{AuthenticatedUrl, CoverArtId, StreamQuality, TrackId};

use super::SubsonicClient;
use crate::SubsonicError;

const STREAM_ENDPOINT: &str = "stream";
const COVER_ART_ENDPOINT: &str = "getCoverArt";
const ID_PARAM: &str = "id";
const SIZE_PARAM: &str = "size";
const MAX_BIT_RATE_PARAM: &str = "maxBitRate";
const FORMAT_PARAM: &str = "format";
const RAW_FORMAT: &str = "raw";
const TIME_OFFSET_PARAM: &str = "timeOffset";

impl SubsonicClient {
    /// # Errors
    ///
    /// Returns [`SubsonicError::Salt`] when a fresh authentication salt cannot
    /// be generated.
    pub fn stream_url(
        &self,
        id: &TrackId,
        quality: StreamQuality,
    ) -> Result<AuthenticatedUrl, SubsonicError> {
        self.build_stream_url(id, quality, None)
    }

    /// # Errors
    ///
    /// Returns [`SubsonicError::Salt`] when a fresh authentication salt cannot
    /// be generated.
    pub fn stream_url_from(
        &self,
        id: &TrackId,
        quality: StreamQuality,
        offset: Duration,
    ) -> Result<AuthenticatedUrl, SubsonicError> {
        self.build_stream_url(id, quality, Some(offset))
    }

    fn build_stream_url(
        &self,
        id: &TrackId,
        quality: StreamQuality,
        offset: Option<Duration>,
    ) -> Result<AuthenticatedUrl, SubsonicError> {
        let mut parameters = vec![(ID_PARAM, id.as_ref())];
        let offset = offset.map(|offset| offset.as_secs().to_string());
        if let Some(offset) = offset.as_deref() {
            parameters.push((TIME_OFFSET_PARAM, offset));
        }
        let bitrate = quality.bitrate().map(|bitrate| bitrate.kbps().to_string());
        if let Some(bitrate) = bitrate.as_deref() {
            parameters.push((MAX_BIT_RATE_PARAM, bitrate));
        }
        parameters.push((
            FORMAT_PARAM,
            quality.format().map_or(RAW_FORMAT, |format| format.name()),
        ));
        self.authenticated_url(STREAM_ENDPOINT, &parameters)
    }

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails or the server answers
    /// with an error response instead of an image.
    pub fn cover_art(
        &self,
        id: &CoverArtId,
        size: Option<NonZeroU32>,
    ) -> Result<Vec<u8>, SubsonicError> {
        with_cover_art_parameters(id, size, |parameters| {
            self.call_bytes(COVER_ART_ENDPOINT, parameters)
        })
    }

    /// # Errors
    ///
    /// Returns [`SubsonicError::Salt`] when a fresh authentication salt cannot
    /// be generated.
    pub fn cover_art_url(
        &self,
        id: &CoverArtId,
        size: Option<NonZeroU32>,
    ) -> Result<AuthenticatedUrl, SubsonicError> {
        with_cover_art_parameters(id, size, |parameters| {
            self.authenticated_url(COVER_ART_ENDPOINT, parameters)
        })
    }
}

fn with_cover_art_parameters<T>(
    id: &CoverArtId,
    size: Option<NonZeroU32>,
    request: impl FnOnce(&[(&str, &str)]) -> T,
) -> T {
    let size = size.map(|size| size.get().to_string());
    let mut parameters = vec![(ID_PARAM, id.as_ref())];

    if let Some(size) = size.as_deref() {
        parameters.push((SIZE_PARAM, size));
    }

    request(&parameters)
}
