mod control_event;
mod request;
#[cfg(test)]
mod test_support;

#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(not(any(
    target_os = "windows",
    target_os = "macos",
    all(
        unix,
        not(any(target_os = "macos", target_os = "ios", target_os = "android"))
    )
)))]
mod unsupported;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
use linux as platform;
#[cfg(target_os = "macos")]
use macos as platform;
#[cfg(not(any(
    target_os = "windows",
    target_os = "macos",
    all(
        unix,
        not(any(target_os = "macos", target_os = "ios", target_os = "android"))
    )
)))]
use unsupported as platform;
#[cfg(target_os = "windows")]
use windows as platform;

use std::time::Duration;

use loom_domain::{NowPlaying, PlaybackState};
use raw_window_handle::RawWindowHandle;
use souvlaki::{MediaControls, MediaMetadata, MediaPlayback, MediaPosition};
use thiserror::Error;

pub use control_event::SEEK_STEP;
pub use request::{REQUEST_CAPACITY, RequestSender, request_channel};

#[derive(Debug, Error)]
pub enum MediaSessionError {
    #[error("the window handle does not belong to this platform")]
    UnexpectedWindow,
    #[error("no D-Bus session bus is available")]
    NoSessionBus,
    #[error("system media controls are not supported on this platform")]
    Unsupported,
    #[error("the system media controls failed")]
    Platform(#[from] souvlaki::Error),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PublishedMetadata {
    title: String,
    artist: Option<String>,
    album: Option<String>,
    duration: Option<Duration>,
    artwork: Option<String>,
}

impl From<&NowPlaying> for PublishedMetadata {
    fn from(now: &NowPlaying) -> Self {
        Self {
            title: now.title.clone(),
            artist: now.artist.clone(),
            album: now.album.clone(),
            duration: now.duration,
            artwork: now.artwork.as_deref().and_then(platform::artwork_url),
        }
    }
}

#[derive(Debug, Default)]
pub struct MediaSession {
    controls: Option<MediaControls>,
    published: Option<PublishedMetadata>,
}

impl MediaSession {
    #[must_use]
    pub fn new(window: RawWindowHandle, requests: RequestSender) -> Self {
        match open(window, requests) {
            Ok(controls) => {
                tracing::info!("system media controls are ready");
                Self {
                    controls: Some(controls),
                    published: None,
                }
            }
            Err(error) => {
                tracing::warn!(%error, "system media controls are unavailable");
                Self::disabled()
            }
        }
    }

    #[must_use]
    pub fn disabled() -> Self {
        Self::default()
    }

    pub fn publish(&mut self, now: &NowPlaying) {
        let Some(controls) = self.controls.as_mut() else {
            return;
        };
        let metadata = PublishedMetadata::from(now);
        if self.published.as_ref() != Some(&metadata) {
            if let Err(error) = controls.set_metadata(MediaMetadata {
                title: Some(&metadata.title),
                album: metadata.album.as_deref(),
                artist: metadata.artist.as_deref(),
                cover_url: metadata.artwork.as_deref(),
                duration: metadata.duration,
            }) {
                tracing::warn!(%error, "could not publish the track to the system media controls");
            }
            self.published = Some(metadata);
        }
        if let Err(error) = controls.set_playback(playback(now.state, now.position)) {
            tracing::warn!(%error, "could not publish the playback state to the system media controls");
        }
    }

    pub fn clear(&mut self) {
        let Some(controls) = self.controls.as_mut() else {
            return;
        };
        self.published = None;
        if let Err(error) = controls.set_playback(MediaPlayback::Stopped) {
            tracing::warn!(%error, "could not clear the system media controls");
        }
        if let Err(error) = controls.set_metadata(MediaMetadata::default()) {
            tracing::warn!(%error, "could not clear the system media controls");
        }
    }
}

fn open(
    window: RawWindowHandle,
    requests: RequestSender,
) -> Result<MediaControls, MediaSessionError> {
    let config = platform::platform_config(window)?;
    let mut controls = MediaControls::new(config)?;
    controls.attach(move |event| {
        if let Some(request) = control_event::request_for(event) {
            requests.deliver(request);
        }
    })?;
    Ok(controls)
}

fn playback(state: PlaybackState, position: Duration) -> MediaPlayback {
    let progress = Some(MediaPosition(position));
    match state {
        PlaybackState::Playing | PlaybackState::Loading => MediaPlayback::Playing { progress },
        PlaybackState::Paused => MediaPlayback::Paused { progress },
        PlaybackState::Stopped => MediaPlayback::Stopped,
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    const POSITION: Duration = Duration::from_secs(42);
    const TRACK_LENGTH: Duration = Duration::from_secs(180);

    fn now_playing() -> NowPlaying {
        NowPlaying {
            title: "Song".to_owned(),
            artist: Some("Artist".to_owned()),
            album: Some("Album".to_owned()),
            duration: Some(TRACK_LENGTH),
            position: POSITION,
            state: PlaybackState::Playing,
            artwork: Some(PathBuf::from("covers").join("ab12")),
        }
    }

    #[test]
    fn a_disabled_session_accepts_updates_and_drops_cleanly() {
        let mut session = MediaSession::disabled();

        session.publish(&now_playing());
        session.clear();
        drop(session);
    }

    #[test]
    fn loading_is_reported_as_playing_so_media_keys_keep_working() {
        assert_eq!(
            playback(PlaybackState::Loading, POSITION),
            MediaPlayback::Playing {
                progress: Some(MediaPosition(POSITION))
            }
        );
        assert_eq!(
            playback(PlaybackState::Stopped, POSITION),
            MediaPlayback::Stopped
        );
    }
}
