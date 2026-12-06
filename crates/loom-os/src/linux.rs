use std::env;
use std::fmt::Write;
use std::path::{Path, PathBuf};

use raw_window_handle::RawWindowHandle;
use souvlaki::PlatformConfig;

use crate::MediaSessionError;

const DISPLAY_NAME: &str = "Loom";
const DBUS_NAME: &str = "loom";
const FILE_URL_PREFIX: &str = "file://";
const UNRESERVED_PATH_BYTES: &[u8] = b"/-_.~";
const SESSION_BUS_ADDRESS: &str = "DBUS_SESSION_BUS_ADDRESS";
const RUNTIME_DIRECTORY: &str = "XDG_RUNTIME_DIR";
const SESSION_BUS_SOCKET: &str = "bus";

pub(crate) fn platform_config(
    _window: RawWindowHandle,
) -> Result<PlatformConfig<'static>, MediaSessionError> {
    if !session_bus_available() {
        return Err(MediaSessionError::NoSessionBus);
    }
    Ok(PlatformConfig {
        display_name: DISPLAY_NAME,
        dbus_name: DBUS_NAME,
        hwnd: None,
    })
}

fn session_bus_available() -> bool {
    env::var_os(SESSION_BUS_ADDRESS).is_some_and(|address| !address.is_empty())
        || env::var_os(RUNTIME_DIRECTORY)
            .map(|directory| PathBuf::from(directory).join(SESSION_BUS_SOCKET))
            .is_some_and(|socket| socket.exists())
}

pub(crate) fn artwork_url(path: &Path) -> Option<String> {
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
