use loom_domain::LibraryItems;

use super::SubsonicClient;
use crate::SubsonicError;
use crate::library::StarredPayload;

const STARRED_ENDPOINT: &str = "getStarred2";

impl SubsonicClient {
    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails or the server sends an
    /// invalid identifier.
    pub fn starred(&self) -> Result<LibraryItems, SubsonicError> {
        self.call::<StarredPayload>(STARRED_ENDPOINT, &[])?
            .into_items()
    }
}
