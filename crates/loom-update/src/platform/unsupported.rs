use std::path::{Path, PathBuf};

use crate::error::UpdateError;

pub(crate) const ASSET_NAME: Option<&str> = None;

pub(crate) fn installed_copy(_executable: &Path) -> Result<PathBuf, UpdateError> {
    Err(UpdateError::Unsupported)
}

pub(crate) fn staging_directory(installed: &Path) -> PathBuf {
    installed.to_path_buf()
}

pub(crate) fn install(
    _package: &Path,
    _installed: &Path,
    _staging: &Path,
) -> Result<(), UpdateError> {
    Err(UpdateError::Unsupported)
}

pub(crate) fn relaunch(_package: &Path, _installed: &Path) -> Result<(), UpdateError> {
    Err(UpdateError::Unsupported)
}
