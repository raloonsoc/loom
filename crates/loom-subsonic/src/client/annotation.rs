use loom_domain::{AlbumId, ArtistId, Favorite, Rating, TrackId};
use serde::de::IgnoredAny;

use super::SubsonicClient;
use crate::SubsonicError;

const STAR_ENDPOINT: &str = "star";
const UNSTAR_ENDPOINT: &str = "unstar";
const ID_PARAM: &str = "id";
const ALBUM_ID_PARAM: &str = "albumId";
const ARTIST_ID_PARAM: &str = "artistId";
const SET_RATING_ENDPOINT: &str = "setRating";
const RATING_PARAM: &str = "rating";

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum StarTarget {
    Track(TrackId),
    Album(AlbumId),
    Artist(ArtistId),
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
            StarTarget::Artist(id) => (ARTIST_ID_PARAM, id.as_ref()),
        };
        self.call::<IgnoredAny>(endpoint, &[parameter]).map(|_| ())
    }

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails or the server rejects
    /// the rating.
    pub fn set_rating(&self, target: &StarTarget, rating: Rating) -> Result<(), SubsonicError> {
        let stars = u8::from(rating).to_string();
        let id = match target {
            StarTarget::Track(id) => id.as_ref(),
            StarTarget::Album(id) => id.as_ref(),
            StarTarget::Artist(id) => id.as_ref(),
        };
        let parameters = [(ID_PARAM, id), (RATING_PARAM, stars.as_str())];

        self.call::<IgnoredAny>(SET_RATING_ENDPOINT, &parameters)
            .map(|_| ())
    }
}
