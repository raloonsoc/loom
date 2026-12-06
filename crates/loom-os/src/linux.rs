mod mpris;
mod mpris_state;

use std::env;
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, SyncSender, TrySendError};
use std::thread;
use std::time::Duration;

use loom_domain::PlaybackState;
use raw_window_handle::RawWindowHandle;

use crate::{MediaSessionError, RequestSender, Track};
use mpris::Update;

const FILE_URL_PREFIX: &str = "file://";
const UNRESERVED_PATH_BYTES: &[u8] = b"/-_.~";
const SESSION_BUS_ADDRESS: &str = "DBUS_SESSION_BUS_ADDRESS";
const RUNTIME_DIRECTORY: &str = "XDG_RUNTIME_DIR";
const SESSION_BUS_SOCKET: &str = "bus";
const UPDATE_CAPACITY: usize = 32;
const SERVICE_THREAD_NAME: &str = "loom-mpris";

#[derive(Debug)]
pub(crate) struct Controls {
    updates: SyncSender<Update>,
}

impl Controls {
    pub(crate) fn open(
        _window: RawWindowHandle,
        requests: RequestSender,
    ) -> Result<Self, MediaSessionError> {
        if !session_bus_available() {
            return Err(MediaSessionError::NoSessionBus);
        }
        let (updates, received) = mpsc::sync_channel(UPDATE_CAPACITY);
        thread::Builder::new()
            .name(SERVICE_THREAD_NAME.to_owned())
            .spawn(move || {
                if let Err(error) = mpris::serve(requests, &received) {
                    tracing::warn!(%error, "the MPRIS service stopped");
                }
            })
            .map_err(MediaSessionError::Thread)?;
        Ok(Self { updates })
    }

    pub(crate) fn set_track(&mut self, track: &Track) -> Result<(), MediaSessionError> {
        self.send(Update::Track(track.clone()))
    }

    pub(crate) fn set_playback(
        &mut self,
        state: PlaybackState,
        position: Duration,
    ) -> Result<(), MediaSessionError> {
        self.send(Update::Playback { state, position })
    }

    pub(crate) fn clear(&mut self) -> Result<(), MediaSessionError> {
        self.send(Update::Clear)
    }

    fn send(&self, update: Update) -> Result<(), MediaSessionError> {
        self.updates.try_send(update).map_err(|error| match error {
            TrySendError::Full(_) => MediaSessionError::QueueFull,
            TrySendError::Disconnected(_) => MediaSessionError::ServiceStopped,
        })
    }
}

fn session_bus_available() -> bool {
    env::var_os(SESSION_BUS_ADDRESS).is_some_and(|address| !address.is_empty())
        || env::var_os(RUNTIME_DIRECTORY)
            .map(|directory| PathBuf::from(directory).join(SESSION_BUS_SOCKET))
            .is_some_and(|socket| socket.exists())
}

fn artwork_url(path: &Path) -> Option<String> {
    let path = path.to_str()?;
    let mut url = String::from(FILE_URL_PREFIX);
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || UNRESERVED_PATH_BYTES.contains(&byte) {
            url.push(char::from(byte));
        } else {
            write!(url, "%{byte:02X}").ok()?;
        }
    }
    Some(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    const COVER_PATH: &str = "/home/ana maría/.cache/loom/covers/ab12";
    const COVER_URL: &str = "file:///home/ana%20mar%C3%ADa/.cache/loom/covers/ab12";

    #[test]
    fn percent_encodes_the_artwork_path_into_a_file_url() {
        assert_eq!(
            artwork_url(Path::new(COVER_PATH)),
            Some(COVER_URL.to_owned())
        );
    }
}
