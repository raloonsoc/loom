use std::path::Path;

use raw_window_handle::RawWindowHandle;
use souvlaki::PlatformConfig;

use crate::MediaSessionError;

pub(crate) fn platform_config(
    _window: RawWindowHandle,
) -> Result<PlatformConfig<'static>, MediaSessionError> {
    Err(MediaSessionError::Unsupported)
}

pub(crate) fn artwork_url(_path: &Path) -> Option<String> {
    None
}
