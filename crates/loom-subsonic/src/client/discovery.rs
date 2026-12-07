use loom_domain::{ArtistId, ArtistInfo, Track, TrackId};

use super::SubsonicClient;
use crate::SubsonicError;
use crate::library::{
    ArtistInfoPayload, ArtistSimilarSongsPayload, RandomSongsPayload, SimilarSongsPayload,
    TopSongsPayload,
};
use crate::song_query::{RandomSongFilter, SongCount};

const RANDOM_SONGS_ENDPOINT: &str = "getRandomSongs";
const SIMILAR_SONGS_ENDPOINT: &str = "getSimilarSongs";
const ARTIST_SIMILAR_SONGS_ENDPOINT: &str = "getSimilarSongs2";
const TOP_SONGS_ENDPOINT: &str = "getTopSongs";
const ARTIST_INFO_ENDPOINT: &str = "getArtistInfo2";
const SIZE_PARAM: &str = "size";
const COUNT_PARAM: &str = "count";
const ID_PARAM: &str = "id";
const ARTIST_PARAM: &str = "artist";

impl SubsonicClient {
    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails.
    pub fn artist_info(&self, artist: &ArtistId) -> Result<ArtistInfo, SubsonicError> {
        let parameters = [(ID_PARAM, artist.as_ref())];

        Ok(self
            .call::<ArtistInfoPayload>(ARTIST_INFO_ENDPOINT, &parameters)?
            .into_info())
    }

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails or the server sends an
    /// invalid identifier.
    pub fn random_songs(
        &self,
        filter: &RandomSongFilter,
        count: SongCount,
    ) -> Result<Vec<Track>, SubsonicError> {
        let size = count.get().to_string();
        let filters = filter.parameters();
        let folder = self.folder_scope();
        let mut parameters = [(SIZE_PARAM, size.as_str())]
            .into_iter()
            .chain(filters.iter().map(|(name, value)| (*name, value.as_ref())))
            .collect::<Vec<_>>();
        Self::with_folder_scope(&mut parameters, folder.as_ref());

        self.call::<RandomSongsPayload>(RANDOM_SONGS_ENDPOINT, &parameters)?
            .into_tracks()
    }

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails or the server sends an
    /// invalid identifier.
    pub fn similar_songs(
        &self,
        track: &TrackId,
        count: SongCount,
    ) -> Result<Vec<Track>, SubsonicError> {
        let count = count.get().to_string();
        let parameters = [(ID_PARAM, track.as_ref()), (COUNT_PARAM, count.as_str())];

        self.call::<SimilarSongsPayload>(SIMILAR_SONGS_ENDPOINT, &parameters)?
            .into_tracks()
    }

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails or the server sends an
    /// invalid identifier.
    pub fn artist_similar_songs(
        &self,
        artist: &ArtistId,
        count: SongCount,
    ) -> Result<Vec<Track>, SubsonicError> {
        let count = count.get().to_string();
        let parameters = [(ID_PARAM, artist.as_ref()), (COUNT_PARAM, count.as_str())];

        self.call::<ArtistSimilarSongsPayload>(ARTIST_SIMILAR_SONGS_ENDPOINT, &parameters)?
            .into_tracks()
    }

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails or the server sends an
    /// invalid identifier.
    pub fn top_songs(
        &self,
        artist_name: &str,
        count: SongCount,
    ) -> Result<Vec<Track>, SubsonicError> {
        let count = count.get().to_string();
        let parameters = [(ARTIST_PARAM, artist_name), (COUNT_PARAM, count.as_str())];

        self.call::<TopSongsPayload>(TOP_SONGS_ENDPOINT, &parameters)?
            .into_tracks()
    }
}
