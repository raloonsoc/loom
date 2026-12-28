use loom_domain::{LibraryItems, SearchQuery, Track};

use super::SubsonicClient;
use crate::SubsonicError;
use crate::album_query::{Page, SearchPages};
use crate::library::SearchPayload;

const SEARCH_ENDPOINT: &str = "search3";
const QUERY_PARAM: &str = "query";
const ARTIST_COUNT_PARAM: &str = "artistCount";
const ARTIST_OFFSET_PARAM: &str = "artistOffset";
const ALBUM_COUNT_PARAM: &str = "albumCount";
const ALBUM_OFFSET_PARAM: &str = "albumOffset";
const SONG_COUNT_PARAM: &str = "songCount";
const SONG_OFFSET_PARAM: &str = "songOffset";
const EVERY_SONG_QUERY: &str = "";
const NO_RESULTS: &str = "0";

impl SubsonicClient {
    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails or the server sends an
    /// invalid identifier.
    pub fn search(
        &self,
        query: &SearchQuery,
        pages: SearchPages,
    ) -> Result<LibraryItems, SubsonicError> {
        let numbers = [
            pages.artists.size.to_string(),
            pages.artists.offset.to_string(),
            pages.albums.size.to_string(),
            pages.albums.offset.to_string(),
            pages.tracks.size.to_string(),
            pages.tracks.offset.to_string(),
        ];
        let names = [
            ARTIST_COUNT_PARAM,
            ARTIST_OFFSET_PARAM,
            ALBUM_COUNT_PARAM,
            ALBUM_OFFSET_PARAM,
            SONG_COUNT_PARAM,
            SONG_OFFSET_PARAM,
        ];
        let folder = self.folder_scope();
        let mut parameters = [(QUERY_PARAM, query.as_ref())]
            .into_iter()
            .chain(names.into_iter().zip(numbers.iter().map(String::as_str)))
            .collect::<Vec<_>>();
        Self::with_folder_scope(&mut parameters, folder.as_ref());

        self.call::<SearchPayload>(SEARCH_ENDPOINT, &parameters)?
            .into_items()
    }

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails or the server sends an
    /// invalid identifier.
    pub fn songs(&self, page: Page) -> Result<Vec<Track>, SubsonicError> {
        let size = page.size.to_string();
        let offset = page.offset.to_string();
        let folder = self.folder_scope();
        let mut parameters = vec![
            (QUERY_PARAM, EVERY_SONG_QUERY),
            (ARTIST_COUNT_PARAM, NO_RESULTS),
            (ALBUM_COUNT_PARAM, NO_RESULTS),
            (SONG_COUNT_PARAM, size.as_str()),
            (SONG_OFFSET_PARAM, offset.as_str()),
        ];
        Self::with_folder_scope(&mut parameters, folder.as_ref());

        Ok(self
            .call::<SearchPayload>(SEARCH_ENDPOINT, &parameters)?
            .into_items()?
            .tracks)
    }
}
