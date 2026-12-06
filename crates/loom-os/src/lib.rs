#[cfg(any(target_os = "windows", target_os = "macos"))]
mod control_event;
mod request;
#[cfg(any(target_os = "windows", target_os = "macos"))]
mod souvlaki_controls;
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

use std::path::PathBuf;
use std::time::Duration;

use loom_domain::NowPlaying;
use raw_window_handle::RawWindowHandle;
use thiserror::Error;

pub use request::{REQUEST_CAPACITY, RequestSender, request_channel};

pub const SEEK_STEP: Duration = Duration::from_secs(10);

#[derive(Debug, Error)]
pub enum MediaSessionError {
    #[error("the window handle does not belong to this platform")]
    UnexpectedWindow,
    #[error("no D-Bus session bus is available")]
    NoSessionBus,
    #[error("system media controls are not supported on this platform")]
    Unsupported,
    #[error("could not start the media session thread")]
    Thread(#[source] std::io::Error),
    #[error("the media session update queue is full")]
    QueueFull,
    #[error("the media session service has stopped")]
    ServiceStopped,
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    #[error("the system media controls failed")]
    Platform(#[from] souvlaki::Error),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Track {
    pub(crate) title: String,
    pub(crate) artist: Option<String>,
    pub(crate) album: Option<String>,
    pub(crate) duration: Option<Duration>,
    pub(crate) artwork: Option<PathBuf>,
}

impl From<&NowPlaying> for Track {
    fn from(now: &NowPlaying) -> Self {
        Self {
            title: now.title.clone(),
            artist: now.artist.clone(),
            album: now.album.clone(),
            duration: now.duration,
            artwork: now.artwork.clone(),
        }
    }
}

#[derive(Debug, Default)]
pub struct MediaSession {
    controls: Option<platform::Controls>,
    published: Option<Track>,
}

impl MediaSession {
    #[must_use]
    pub fn new(window: RawWindowHandle, requests: RequestSender) -> Self {
        match platform::Controls::open(window, requests) {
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
        let track = Track::from(now);
        if self.published.as_ref() != Some(&track) {
            if let Err(error) = controls.set_track(&track) {
                tracing::warn!(%error, "could not publish the track to the system media controls");
            }
            self.published = Some(track);
        }
        if let Err(error) = controls.set_playback(now.state, now.position) {
            tracing::warn!(%error, "could not publish the playback state to the system media controls");
        }
    }

    pub fn clear(&mut self) {
        let Some(controls) = self.controls.as_mut() else {
            return;
        };
        self.published = None;
        if let Err(error) = controls.clear() {
            tracing::warn!(%error, "could not clear the system media controls");
        }
    }
}

#[cfg(test)]
mod tests {
    use loom_domain::PlaybackState;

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
}
