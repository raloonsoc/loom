use loom_domain::{AlbumId, Favorite, TrackId};
use serde::de::IgnoredAny;

use super::SubsonicClient;
use crate::SubsonicError;

const STAR_ENDPOINT: &str = "star";
const UNSTAR_ENDPOINT: &str = "unstar";
const ID_PARAM: &str = "id";
const ALBUM_ID_PARAM: &str = "albumId";

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum StarTarget {
    Track(TrackId),
    Album(AlbumId),
}

impl SubsonicClient {
    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails or the server rejects
    /// the change.
    pub fn set_favorite(
        &self,
        target: &StarTarget,
        favorite: Favorite,
    ) -> Result<(), SubsonicError> {
        let endpoint = match favorite {
            Favorite::Starred => STAR_ENDPOINT,
            Favorite::Unstarred => UNSTAR_ENDPOINT,
        };
        let parameter = match target {
            StarTarget::Track(id) => (ID_PARAM, id.as_ref()),
            StarTarget::Album(id) => (ALBUM_ID_PARAM, id.as_ref()),
        };
        self.get::<IgnoredAny>(endpoint, &[parameter]).map(|_| ())
    }
}
