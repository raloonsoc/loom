use std::time::Duration;

use loom_domain::PlaybackState;
use raw_window_handle::RawWindowHandle;
use souvlaki::{MediaControls, MediaMetadata, MediaPlayback, MediaPosition};

use crate::{MediaSessionError, RequestSender, Track, control_event, platform};

#[derive(Debug)]
pub(crate) struct Controls(MediaControls);

impl Controls {
    pub(crate) fn open(
        window: RawWindowHandle,
        requests: RequestSender,
    ) -> Result<Self, MediaSessionError> {
        let config = platform::platform_config(window)?;
        let mut controls = MediaControls::new(config)?;
        controls.attach(move |event| {
            if let Some(request) = control_event::request_for(event) {
                requests.deliver(request);
            }
        })?;
        Ok(Self(controls))
    }

    pub(crate) fn set_track(&mut self, track: &Track) -> Result<(), MediaSessionError> {
        let artwork = track.artwork.as_deref().and_then(platform::artwork_url);
        self.0.set_metadata(MediaMetadata {
            title: Some(&track.title),
            album: track.album.as_deref(),
            artist: track.artist.as_deref(),
            cover_url: artwork.as_deref(),
            duration: track.duration,
        })?;
        Ok(())
    }

    pub(crate) fn set_playback(
        &mut self,
        state: PlaybackState,
        position: Duration,
    ) -> Result<(), MediaSessionError> {
        self.0.set_playback(playback(state, position))?;
        Ok(())
    }

    pub(crate) fn clear(&mut self) -> Result<(), MediaSessionError> {
        self.0.set_playback(MediaPlayback::Stopped)?;
        self.0.set_metadata(MediaMetadata::default())?;
        Ok(())
    }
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
    use super::*;

    const POSITION: Duration = Duration::from_secs(42);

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
