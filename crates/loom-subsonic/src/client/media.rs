use std::num::NonZeroU32;

use loom_domain::{AuthenticatedUrl, CoverArtId, TrackId};

use super::SubsonicClient;
use crate::SubsonicError;

const STREAM_ENDPOINT: &str = "stream";
const COVER_ART_ENDPOINT: &str = "getCoverArt";
const ID_PARAM: &str = "id";
const SIZE_PARAM: &str = "size";

impl SubsonicClient {
    /// # Errors
    ///
    /// Returns [`SubsonicError::Salt`] when a fresh authentication salt cannot
    /// be generated.
    pub fn stream_url(&self, id: &TrackId) -> Result<AuthenticatedUrl, SubsonicError> {
        self.authenticated_url(STREAM_ENDPOINT, &[(ID_PARAM, id.as_ref())])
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
            self.get_bytes(COVER_ART_ENDPOINT, parameters)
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
