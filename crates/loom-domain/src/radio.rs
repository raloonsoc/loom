use std::str::FromStr;

use thiserror::Error;

use crate::credits::ArtistCredits;
use crate::id::{IdError, RadioStationId, TrackId};
use crate::library::{Favorite, Track, TrackOrigin};
use crate::rating::Rating;
use crate::replay_gain::ReplayGain;
use crate::track_format::TrackFormat;

const HTTP_PREFIX: &str = "http://";
const HTTPS_PREFIX: &str = "https://";
const QUERY_START: char = '?';
const FRAGMENT_START: char = '#';
const PLS_EXTENSION: &str = ".pls";
const M3U_EXTENSIONS: [&str; 2] = [".m3u", ".m3u8"];
const PLS_FILE_KEY: &str = "file";
const PLS_KEY_SEPARATOR: char = '=';
const M3U_COMMENT: char = '#';

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum StationUrlError {
    #[error("station URL must use the http or https scheme")]
    UnsupportedScheme,
    #[error("station URL must include a host")]
    MissingHost,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StationUrl(String);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StationPlaylist {
    Pls,
    M3u,
}

impl StationUrl {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    #[must_use]
    pub fn playlist(&self) -> Option<StationPlaylist> {
        let path = self
            .0
            .split([QUERY_START, FRAGMENT_START])
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        if path.ends_with(PLS_EXTENSION) {
            return Some(StationPlaylist::Pls);
        }
        M3U_EXTENSIONS
            .iter()
            .any(|extension| path.ends_with(extension))
            .then_some(StationPlaylist::M3u)
    }
}

impl TryFrom<&str> for StationUrl {
    type Error = StationUrlError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        let value = value.trim();
        let lowered = value.to_ascii_lowercase();
        let host = [HTTP_PREFIX, HTTPS_PREFIX]
            .iter()
            .find(|prefix| lowered.starts_with(*prefix))
            .map(|prefix| &value[prefix.len()..])
            .ok_or(StationUrlError::UnsupportedScheme)?;
        if host.is_empty() || host.starts_with('/') {
            return Err(StationUrlError::MissingHost);
        }
        Ok(Self(value.to_owned()))
    }
}

impl TryFrom<String> for StationUrl {
    type Error = StationUrlError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::try_from(value.as_str())
    }
}

impl FromStr for StationUrl {
    type Err = StationUrlError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::try_from(value)
    }
}

impl StationPlaylist {
    #[must_use]
    pub fn first_stream(self, text: &str) -> Option<StationUrl> {
        text.lines()
            .map(str::trim)
            .filter_map(|line| match self {
                Self::Pls => pls_entry(line),
                Self::M3u => (!line.starts_with(M3U_COMMENT)).then_some(line),
            })
            .find_map(|candidate| StationUrl::try_from(candidate).ok())
    }
}

fn pls_entry(line: &str) -> Option<&str> {
    let (key, value) = line.split_once(PLS_KEY_SEPARATOR)?;
    key.trim()
        .to_ascii_lowercase()
        .starts_with(PLS_FILE_KEY)
        .then_some(value.trim())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RadioStation {
    pub id: RadioStationId,
    pub name: String,
    pub stream_url: StationUrl,
    pub homepage: Option<String>,
}

impl TryFrom<&RadioStation> for Track {
    type Error = IdError;

    fn try_from(station: &RadioStation) -> Result<Self, Self::Error> {
        Ok(Self {
            id: TrackId::try_from(station.id.as_ref())?,
            title: station.name.clone(),
            album: None,
            album_id: None,
            artists: ArtistCredits::default(),
            album_artists: ArtistCredits::default(),
            contributors: Vec::new(),
            track_number: None,
            disc_number: None,
            year: None,
            genre: None,
            duration: None,
            cover_art: None,
            favorite: Favorite::Unstarred,
            rating: Rating::Unrated,
            replay_gain: ReplayGain::default(),
            format: TrackFormat::default(),
            last_played: None,
            origin: TrackOrigin::Radio(station.stream_url.clone()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLS: &str = "[playlist]\nNumberOfEntries=2\nFile1=https://ice.example.com/jazz.mp3\nTitle1=Jazz\nFile2=http://backup.example.com/jazz\nVersion=2\n";
    const M3U: &str = "#EXTM3U\n#EXTINF:-1,Jazz FM\n\nhttp://ice.example.com:8000/jazz\n";
    const PLS_WITHOUT_STREAM: &str = "[playlist]\nNumberOfEntries=0\n";

    fn url(text: &str) -> Result<StationUrl, StationUrlError> {
        StationUrl::try_from(text)
    }

    #[test]
    fn accepts_http_and_https_station_urls() {
        assert!(url("http://radio.example.com/live").is_ok());
        assert!(url(" HTTPS://radio.example.com:8443/stream ").is_ok());
    }

    #[test]
    fn rejects_other_schemes_and_missing_hosts() {
        assert_eq!(
            url("rtsp://radio.example.com/live"),
            Err(StationUrlError::UnsupportedScheme)
        );
        assert_eq!(url("http:///live"), Err(StationUrlError::MissingHost));
    }

    #[test]
    fn recognizes_playlist_urls_by_extension_ignoring_the_query() -> Result<(), StationUrlError> {
        assert_eq!(
            url("https://radio.example.com/listen.PLS?sid=1")?.playlist(),
            Some(StationPlaylist::Pls)
        );
        assert_eq!(
            url("https://radio.example.com/listen.m3u8")?.playlist(),
            Some(StationPlaylist::M3u)
        );
        assert_eq!(url("https://radio.example.com/live.mp3")?.playlist(), None);
        Ok(())
    }

    #[test]
    fn reads_the_first_stream_of_a_pls_playlist() -> Result<(), StationUrlError> {
        assert_eq!(
            StationPlaylist::Pls.first_stream(PLS),
            Some(url("https://ice.example.com/jazz.mp3")?)
        );
        assert_eq!(StationPlaylist::Pls.first_stream(PLS_WITHOUT_STREAM), None);
        Ok(())
    }

    #[test]
    fn reads_the_first_stream_of_an_m3u_playlist() -> Result<(), StationUrlError> {
        assert_eq!(
            StationPlaylist::M3u.first_stream(M3U),
            Some(url("http://ice.example.com:8000/jazz")?)
        );
        Ok(())
    }

    #[test]
    fn a_station_plays_as_a_live_track_without_duration() -> Result<(), Box<dyn std::error::Error>>
    {
        let station = RadioStation {
            id: RadioStationId::try_from("st-1")?,
            name: "Jazz FM".to_owned(),
            stream_url: url("https://ice.example.com/jazz.pls")?,
            homepage: None,
        };

        let track = Track::try_from(&station)?;

        assert_eq!(track.title, "Jazz FM");
        assert_eq!(track.duration, None);
        assert!(track.is_live());
        Ok(())
    }
}
