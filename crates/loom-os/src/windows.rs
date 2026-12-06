use std::ffi::c_void;
use std::path::Path;
use std::ptr;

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
    let RawWindowHandle::Win32(handle) = window else {
        return Err(MediaSessionError::UnexpectedWindow);
    };
    let hwnd = ptr::with_exposed_provenance_mut::<c_void>(handle.hwnd.get().cast_unsigned());
    Ok(PlatformConfig {
        display_name: DISPLAY_NAME,
        dbus_name: UNUSED_DBUS_NAME,
        hwnd: Some(hwnd),
    })
}

pub(crate) fn artwork_url(path: &Path) -> Option<String> {
    path.to_str().map(|path| format!("{FILE_URL_PREFIX}{path}"))
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroIsize;

    use raw_window_handle::{WebWindowHandle, Win32WindowHandle};

    use super::*;

    const HWND: NonZeroIsize = NonZeroIsize::new(0x1234).unwrap();
    const WEB_WINDOW_ID: u32 = 1;
    const COVER_PATH: &str = r"C:\Users\Ana María\AppData\Local\loom\covers\ab12";
    const COVER_URL: &str = r"file://C:\Users\Ana María\AppData\Local\loom\covers\ab12";

    #[test]
    fn passes_the_window_handle_to_the_system_media_controls() {
        let config = platform_config(RawWindowHandle::Win32(Win32WindowHandle::new(HWND)));

        assert_eq!(
            config
                .ok()
                .and_then(|config| config.hwnd)
                .map(<*mut c_void>::addr),
            usize::try_from(HWND.get()).ok()
        );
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
