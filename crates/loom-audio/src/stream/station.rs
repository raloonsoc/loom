use loom_domain::{StationPlaylist, StationUrl};
use ureq::http::header::CONTENT_TYPE;
use ureq::http::{HeaderMap, Response};

use super::StreamError;

const MAX_PLAYLIST_BYTES: u64 = 64 * 1024;
const MIME_PARAMETER_SEPARATOR: char = ';';
const PLS_TYPES: [&str; 2] = ["audio/x-scpls", "application/pls+xml"];
const M3U_TYPES: [&str; 4] = [
    "audio/x-mpegurl",
    "audio/mpegurl",
    "application/x-mpegurl",
    "application/vnd.apple.mpegurl",
];

pub(super) fn playlist_kind(url: &StationUrl, headers: &HeaderMap) -> Option<StationPlaylist> {
    url.playlist().or_else(|| {
        let mime = headers
            .get(CONTENT_TYPE)?
            .to_str()
            .ok()?
            .split(MIME_PARAMETER_SEPARATOR)
            .next()?
            .trim()
            .to_ascii_lowercase();
        if PLS_TYPES.contains(&mime.as_str()) {
            return Some(StationPlaylist::Pls);
        }
        M3U_TYPES
            .contains(&mime.as_str())
            .then_some(StationPlaylist::M3u)
    })
}

pub(super) fn first_stream(
    response: Response<ureq::Body>,
    playlist: StationPlaylist,
) -> Result<StationUrl, StreamError> {
    let text = response
        .into_body()
        .with_config()
        .limit(MAX_PLAYLIST_BYTES)
        .read_to_string()?;
    playlist
        .first_stream(&text)
        .ok_or(StreamError::EmptyPlaylist)
}
