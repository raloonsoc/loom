use std::num::NonZeroU32;

use loom_domain::{Album, AlbumDetail, AlbumId, CoverArtId};
use loom_subsonic::{AlbumListType, Page, SubsonicClient, SubsonicError};

pub trait MusicLibrary: Send + Sync {
    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the page cannot be fetched.
    fn albums(&self, page: Page) -> Result<Vec<Album>, SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the album cannot be fetched.
    fn album(&self, id: &AlbumId) -> Result<AlbumDetail, SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the cover art cannot be fetched.
    fn cover_art(&self, id: &CoverArtId, size: NonZeroU32) -> Result<Vec<u8>, SubsonicError>;
}

impl MusicLibrary for SubsonicClient {
    fn albums(&self, page: Page) -> Result<Vec<Album>, SubsonicError> {
        self.album_list(AlbumListType::AlphabeticalByName, page)
    }

    fn album(&self, id: &AlbumId) -> Result<AlbumDetail, SubsonicError> {
        SubsonicClient::album(self, id)
    }

    fn cover_art(&self, id: &CoverArtId, size: NonZeroU32) -> Result<Vec<u8>, SubsonicError> {
        SubsonicClient::cover_art(self, id, Some(size))
    }
}
