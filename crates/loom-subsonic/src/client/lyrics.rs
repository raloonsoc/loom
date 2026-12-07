use loom_domain::{Lyrics, OpenSubsonicExtension, Track};

use super::SubsonicClient;
use crate::SubsonicError;
use crate::library::{ClassicLyricsPayload, LyricsListPayload};

const LYRICS_BY_SONG_ID_ENDPOINT: &str = "getLyricsBySongId";
const LYRICS_ENDPOINT: &str = "getLyrics";
const ID_PARAM: &str = "id";
const ARTIST_PARAM: &str = "artist";
const TITLE_PARAM: &str = "title";

impl SubsonicClient {
    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails or the server reports
    /// an error response.
    #[tracing::instrument(skip_all, fields(track_id = %track.id))]
    pub fn lyrics(&self, track: &Track) -> Result<Option<Lyrics>, SubsonicError> {
        if self
            .capabilities
            .supports(OpenSubsonicExtension::SongLyrics)
        {
            let parameters = [(ID_PARAM, track.id.as_ref())];
            return Ok(self
                .call::<LyricsListPayload>(LYRICS_BY_SONG_ID_ENDPOINT, &parameters)?
                .into_lyrics());
        }

        let mut parameters = vec![(TITLE_PARAM, track.title.as_str())];
        if let Some(artist) = track.artists.display.as_deref() {
            parameters.push((ARTIST_PARAM, artist));
        }
        Ok(self
            .call::<ClassicLyricsPayload>(LYRICS_ENDPOINT, &parameters)?
            .into_lyrics())
    }
}
