use loom_domain::{Playlist, PlaylistDetail, PlaylistId};

use super::SubsonicClient;
use crate::SubsonicError;
use crate::library::{PlaylistDetailPayload, PlaylistsPayload};

const PLAYLISTS_ENDPOINT: &str = "getPlaylists";
const PLAYLIST_ENDPOINT: &str = "getPlaylist";
const ID_PARAM: &str = "id";

impl SubsonicClient {
    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails or the server sends an
    /// invalid identifier.
    pub fn playlists(&self) -> Result<Vec<Playlist>, SubsonicError> {
        self.get::<PlaylistsPayload>(PLAYLISTS_ENDPOINT, &[])?
            .into_playlists()
    }

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails, the playlist is
    /// missing, or the server sends an invalid identifier.
    pub fn playlist(&self, id: &PlaylistId) -> Result<PlaylistDetail, SubsonicError> {
        self.get::<PlaylistDetailPayload>(PLAYLIST_ENDPOINT, &[(ID_PARAM, id.as_ref())])?
            .into_detail()
    }
}
