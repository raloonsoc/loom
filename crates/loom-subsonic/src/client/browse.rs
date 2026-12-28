use loom_domain::{
    Album, AlbumDetail, AlbumId, Artist, ArtistDetail, ArtistId, Genre, Track, TrackCount, TrackId,
};

use super::SubsonicClient;
use crate::SubsonicError;
use crate::album_query::{AlbumListType, Page};
use crate::library::{
    AlbumDetailPayload, AlbumListPayload, ArtistDetailPayload, ArtistsPayload, GenresPayload,
    ScanStatusPayload, SongDetailPayload,
};

const ARTISTS_ENDPOINT: &str = "getArtists";
const ARTIST_ENDPOINT: &str = "getArtist";
const ALBUM_LIST_ENDPOINT: &str = "getAlbumList2";
const ALBUM_ENDPOINT: &str = "getAlbum";
const SONG_ENDPOINT: &str = "getSong";
const GENRES_ENDPOINT: &str = "getGenres";
const SCAN_STATUS_ENDPOINT: &str = "getScanStatus";
const LIST_TYPE_PARAM: &str = "type";
const SIZE_PARAM: &str = "size";
const OFFSET_PARAM: &str = "offset";
const ID_PARAM: &str = "id";

impl SubsonicClient {
    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails or the server sends an
    /// invalid identifier.
    pub fn artists(&self) -> Result<Vec<Artist>, SubsonicError> {
        let folder = self.folder_scope();
        let mut parameters = Vec::new();
        Self::with_folder_scope(&mut parameters, folder.as_ref());

        self.call::<ArtistsPayload>(ARTISTS_ENDPOINT, &parameters)?
            .into_artists()
    }

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails, the artist is missing,
    /// or the server sends an invalid identifier.
    pub fn artist(&self, id: &ArtistId) -> Result<ArtistDetail, SubsonicError> {
        let parameters = [(ID_PARAM, id.as_ref())];

        self.call::<ArtistDetailPayload>(ARTIST_ENDPOINT, &parameters)?
            .into_detail()
    }

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails or the server sends an
    /// invalid identifier.
    pub fn album_list(
        &self,
        list_type: &AlbumListType,
        page: Page,
    ) -> Result<Vec<Album>, SubsonicError> {
        let size = page.size.to_string();
        let offset = page.offset.to_string();
        let filters = list_type.filter_parameters();
        let folder = self.folder_scope();
        let mut parameters = [
            (LIST_TYPE_PARAM, list_type.wire_name()),
            (SIZE_PARAM, size.as_str()),
            (OFFSET_PARAM, offset.as_str()),
        ]
        .into_iter()
        .chain(filters.iter().map(|(name, value)| (*name, value.as_ref())))
        .collect::<Vec<_>>();
        Self::with_folder_scope(&mut parameters, folder.as_ref());

        self.call::<AlbumListPayload>(ALBUM_LIST_ENDPOINT, &parameters)?
            .into_albums()
    }

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails, the album is missing,
    /// or the server sends an invalid identifier.
    pub fn album(&self, id: &AlbumId) -> Result<AlbumDetail, SubsonicError> {
        let parameters = [(ID_PARAM, id.as_ref())];

        self.call::<AlbumDetailPayload>(ALBUM_ENDPOINT, &parameters)?
            .into_detail()
    }

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails, the song is missing,
    /// or the server sends an invalid identifier.
    pub fn song(&self, id: &TrackId) -> Result<Track, SubsonicError> {
        let parameters = [(ID_PARAM, id.as_ref())];

        self.call::<SongDetailPayload>(SONG_ENDPOINT, &parameters)?
            .into_track()
    }

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails.
    pub fn genres(&self) -> Result<Vec<Genre>, SubsonicError> {
        Ok(self
            .call::<GenresPayload>(GENRES_ENDPOINT, &[])?
            .into_genres())
    }

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails, including on servers
    /// that do not implement `getScanStatus`.
    pub fn track_count(&self) -> Result<Option<TrackCount>, SubsonicError> {
        Ok(self
            .call::<ScanStatusPayload>(SCAN_STATUS_ENDPOINT, &[])?
            .into_track_count())
    }
}
