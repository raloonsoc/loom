use std::num::NonZeroU32;

use loom_domain::{
    Album, AlbumDetail, AlbumId, ArtistDetail, ArtistId, CoverArtId, Favorite, LibraryItems,
    Lyrics, SearchQuery, Track,
};
use loom_subsonic::{AlbumListType, Page, SearchPages, StarTarget, SubsonicClient, SubsonicError};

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
    /// Returns [`SubsonicError`] when the artist cannot be fetched.
    fn artist(&self, id: &ArtistId) -> Result<ArtistDetail, SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the search cannot be run.
    fn search(
        &self,
        query: &SearchQuery,
        pages: SearchPages,
    ) -> Result<LibraryItems, SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the starred items cannot be fetched.
    fn starred(&self) -> Result<LibraryItems, SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the cover art cannot be fetched.
    fn cover_art(&self, id: &CoverArtId, size: NonZeroU32) -> Result<Vec<u8>, SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the server does not record the change.
    fn set_favorite(&self, target: &StarTarget, favorite: Favorite) -> Result<(), SubsonicError>;

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the lyrics cannot be fetched.
    fn lyrics(&self, track: &Track) -> Result<Option<Lyrics>, SubsonicError>;
}

impl MusicLibrary for SubsonicClient {
    fn albums(&self, page: Page) -> Result<Vec<Album>, SubsonicError> {
        self.album_list(AlbumListType::AlphabeticalByName, page)
    }

    fn album(&self, id: &AlbumId) -> Result<AlbumDetail, SubsonicError> {
        SubsonicClient::album(self, id)
    }

    fn artist(&self, id: &ArtistId) -> Result<ArtistDetail, SubsonicError> {
        SubsonicClient::artist(self, id)
    }

    fn search(
        &self,
        query: &SearchQuery,
        pages: SearchPages,
    ) -> Result<LibraryItems, SubsonicError> {
        SubsonicClient::search(self, query, pages)
    }

    fn starred(&self) -> Result<LibraryItems, SubsonicError> {
        SubsonicClient::starred(self)
    }

    fn cover_art(&self, id: &CoverArtId, size: NonZeroU32) -> Result<Vec<u8>, SubsonicError> {
        SubsonicClient::cover_art(self, id, Some(size))
    }

    fn set_favorite(&self, target: &StarTarget, favorite: Favorite) -> Result<(), SubsonicError> {
        SubsonicClient::set_favorite(self, target, favorite)
    }

    fn lyrics(&self, track: &Track) -> Result<Option<Lyrics>, SubsonicError> {
        SubsonicClient::lyrics(self, track)
    }
}
