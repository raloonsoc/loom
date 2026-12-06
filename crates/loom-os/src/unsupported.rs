use std::time::Duration;

use loom_domain::PlaybackState;
use raw_window_handle::RawWindowHandle;

use crate::{MediaSessionError, RequestSender, Track};

#[derive(Debug)]
pub(crate) enum Controls {}

impl Controls {
    pub(crate) fn open(
        _window: RawWindowHandle,
        _requests: RequestSender,
    ) -> Result<Self, MediaSessionError> {
        Err(MediaSessionError::Unsupported)
    }

    pub(crate) fn set_track(&mut self, _track: &Track) -> Result<(), MediaSessionError> {
        match *self {}
    }

    pub(crate) fn set_playback(
        &mut self,
        _state: PlaybackState,
        _position: Duration,
    ) -> Result<(), MediaSessionError> {
        match *self {}
    }

    pub(crate) fn clear(&mut self) -> Result<(), MediaSessionError> {
        match *self {}
    }
}
