use std::path::Path;

use raw_window_handle::RawWindowHandle;
use souvlaki::PlatformConfig;

use crate::MediaSessionError;
pub(crate) use crate::souvlaki_controls::Controls;

const DISPLAY_NAME: &str = "Loom";
const UNUSED_DBUS_NAME: &str = "";
const FILE_URL_PREFIX: &str = "file://";

pub(crate) fn platform_config(
    window: RawWindowHandle,
) -> Result<PlatformConfig<'static>, MediaSessionError> {
    let RawWindowHandle::AppKit(_) = window else {
        return Err(MediaSessionError::UnexpectedWindow);
    };
    Ok(PlatformConfig {
        display_name: DISPLAY_NAME,
        dbus_name: UNUSED_DBUS_NAME,
        hwnd: None,
    })
}

pub(crate) fn artwork_url(path: &Path) -> Option<String> {
    path.to_str().map(|path| format!("{FILE_URL_PREFIX}{path}"))
}

#[cfg(test)]
mod tests {
    use std::ffi::c_void;
    use std::ptr::NonNull;

    use raw_window_handle::{AppKitWindowHandle, WebWindowHandle};

    use super::*;

    const WEB_WINDOW_ID: u32 = 1;
    const COVER_PATH: &str = "/Users/ana maría/Library/Caches/loom/covers/ab12";
    const COVER_URL: &str = "file:///Users/ana maría/Library/Caches/loom/covers/ab12";

    #[test]
    fn accepts_an_appkit_window() {
        let view = NonNull::<c_void>::dangling();

        let config = platform_config(RawWindowHandle::AppKit(AppKitWindowHandle::new(view)));

        assert!(config.is_ok_and(|config| config.hwnd.is_none()));
    }

    #[test]
    fn rejects_a_window_handle_from_another_platform() {
        let config = platform_config(RawWindowHandle::Web(WebWindowHandle::new(WEB_WINDOW_ID)));

        assert!(matches!(config, Err(MediaSessionError::UnexpectedWindow)));
    }

    #[test]
    fn hands_the_artwork_over_as_an_unencoded_file_url() {
        assert_eq!(
            artwork_url(Path::new(COVER_PATH)),
            Some(COVER_URL.to_owned())
        );
    }
}
