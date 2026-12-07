use std::time::Duration;

use loom_domain::{Bookmark, TrackId};
use serde::de::IgnoredAny;

use super::SubsonicClient;
use crate::SubsonicError;
use crate::library::BookmarksPayload;

const BOOKMARKS_ENDPOINT: &str = "getBookmarks";
const CREATE_BOOKMARK_ENDPOINT: &str = "createBookmark";
const DELETE_BOOKMARK_ENDPOINT: &str = "deleteBookmark";
const ID_PARAM: &str = "id";
const POSITION_PARAM: &str = "position";

impl SubsonicClient {
    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails, including on servers
    /// without bookmarks, or the server sends an invalid identifier.
    pub fn bookmarks(&self) -> Result<Vec<Bookmark>, SubsonicError> {
        self.call::<BookmarksPayload>(BOOKMARKS_ENDPOINT, &[])?
            .into_bookmarks()
    }

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails.
    pub fn save_bookmark(&self, bookmark: &Bookmark) -> Result<(), SubsonicError> {
        let position = millis(bookmark.position).to_string();
        let parameters = [
            (ID_PARAM, bookmark.track.as_ref()),
            (POSITION_PARAM, position.as_str()),
        ];

        self.call::<IgnoredAny>(CREATE_BOOKMARK_ENDPOINT, &parameters)
            .map(|_| ())
    }

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails.
    pub fn delete_bookmark(&self, track: &TrackId) -> Result<(), SubsonicError> {
        self.call::<IgnoredAny>(DELETE_BOOKMARK_ENDPOINT, &[(ID_PARAM, track.as_ref())])
            .map(|_| ())
    }
}

fn millis(position: Duration) -> u64 {
    u64::try_from(position.as_millis()).unwrap_or(u64::MAX)
}
