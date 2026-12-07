use loom_domain::{Playlist, PlaylistDetail, PlaylistId, PlaylistVisibility, TrackId};
use serde::de::IgnoredAny;

use super::SubsonicClient;
use crate::SubsonicError;
use crate::library::{CreatedPlaylistPayload, PlaylistDetailPayload, PlaylistsPayload};

const PLAYLISTS_ENDPOINT: &str = "getPlaylists";
const PLAYLIST_ENDPOINT: &str = "getPlaylist";
const CREATE_ENDPOINT: &str = "createPlaylist";
const UPDATE_ENDPOINT: &str = "updatePlaylist";
const DELETE_ENDPOINT: &str = "deletePlaylist";
const ID_PARAM: &str = "id";
const NAME_PARAM: &str = "name";
const PLAYLIST_ID_PARAM: &str = "playlistId";
const SONG_ID_PARAM: &str = "songId";
const COMMENT_PARAM: &str = "comment";
const PUBLIC_PARAM: &str = "public";
const SONG_ID_TO_ADD_PARAM: &str = "songIdToAdd";
const SONG_INDEX_TO_REMOVE_PARAM: &str = "songIndexToRemove";
const PUBLIC_VALUE: &str = "true";
const PRIVATE_VALUE: &str = "false";

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlaylistChanges {
    pub name: Option<String>,
    pub comment: Option<String>,
    pub visibility: Option<PlaylistVisibility>,
    pub added: Vec<TrackId>,
    pub removed: Vec<usize>,
}

impl PlaylistChanges {
    #[must_use]
    pub fn removal_order(&self) -> Vec<usize> {
        let mut removed = self.removed.clone();
        removed.sort_unstable_by(|left, right| right.cmp(left));
        removed.dedup();
        removed
    }
}

const fn visibility_value(visibility: PlaylistVisibility) -> &'static str {
    match visibility {
        PlaylistVisibility::Public => PUBLIC_VALUE,
        PlaylistVisibility::Private => PRIVATE_VALUE,
    }
}

impl SubsonicClient {
    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails or the server sends an
    /// invalid identifier.
    pub fn playlists(&self) -> Result<Vec<Playlist>, SubsonicError> {
        self.call::<PlaylistsPayload>(PLAYLISTS_ENDPOINT, &[])?
            .into_playlists()
    }

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails, the playlist is
    /// missing, or the server sends an invalid identifier.
    pub fn playlist(&self, id: &PlaylistId) -> Result<PlaylistDetail, SubsonicError> {
        self.call::<PlaylistDetailPayload>(PLAYLIST_ENDPOINT, &[(ID_PARAM, id.as_ref())])?
            .into_detail()
    }

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails or the server rejects
    /// the playlist.
    pub fn create_playlist(
        &self,
        name: &str,
        tracks: &[TrackId],
    ) -> Result<Option<PlaylistDetail>, SubsonicError> {
        let parameters = [(NAME_PARAM, name)]
            .into_iter()
            .chain(tracks.iter().map(|track| (SONG_ID_PARAM, track.as_ref())))
            .collect::<Vec<_>>();

        self.call::<CreatedPlaylistPayload>(CREATE_ENDPOINT, &parameters)?
            .into_detail()
    }

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails or the server rejects
    /// the new track list.
    pub fn replace_playlist_tracks(
        &self,
        id: &PlaylistId,
        tracks: &[TrackId],
    ) -> Result<(), SubsonicError> {
        let parameters = [(PLAYLIST_ID_PARAM, id.as_ref())]
            .into_iter()
            .chain(tracks.iter().map(|track| (SONG_ID_PARAM, track.as_ref())))
            .collect::<Vec<_>>();

        self.call::<IgnoredAny>(CREATE_ENDPOINT, &parameters)
            .map(|_| ())
    }

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails or the server rejects
    /// the changes.
    pub fn update_playlist(
        &self,
        id: &PlaylistId,
        changes: &PlaylistChanges,
    ) -> Result<(), SubsonicError> {
        let removed = changes
            .removal_order()
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>();
        let parameters = [(PLAYLIST_ID_PARAM, id.as_ref())]
            .into_iter()
            .chain(changes.name.as_deref().map(|name| (NAME_PARAM, name)))
            .chain(
                changes
                    .comment
                    .as_deref()
                    .map(|comment| (COMMENT_PARAM, comment)),
            )
            .chain(
                changes
                    .visibility
                    .map(|visibility| (PUBLIC_PARAM, visibility_value(visibility))),
            )
            .chain(
                changes
                    .added
                    .iter()
                    .map(|track| (SONG_ID_TO_ADD_PARAM, track.as_ref())),
            )
            .chain(
                removed
                    .iter()
                    .map(|index| (SONG_INDEX_TO_REMOVE_PARAM, index.as_str())),
            )
            .collect::<Vec<_>>();

        self.call::<IgnoredAny>(UPDATE_ENDPOINT, &parameters)
            .map(|_| ())
    }

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails or the server refuses
    /// to delete the playlist.
    pub fn delete_playlist(&self, id: &PlaylistId) -> Result<(), SubsonicError> {
        self.call::<IgnoredAny>(DELETE_ENDPOINT, &[(ID_PARAM, id.as_ref())])
            .map(|_| ())
    }
}
