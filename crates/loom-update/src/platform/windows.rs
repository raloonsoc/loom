use std::path::{Path, PathBuf};
use std::process::Command;

use crate::error::UpdateError;

const ASSET: &str = "Loom-windows-x86_64-setup.exe";
pub(crate) const ASSET_NAME: Option<&str> = Some(ASSET);
const STAGING: &str = "loom-update";
const UNINSTALLER: &str = "unins000.exe";
const SILENT_INSTALL: [&str; 5] = [
    "/VERYSILENT",
    "/SUPPRESSMSGBOXES",
    "/NORESTART",
    "/CURRENTUSER",
    "/relaunch=yes",
];

pub(crate) fn installed_copy(executable: &Path) -> Result<PathBuf, UpdateError> {
    executable
        .with_file_name(UNINSTALLER)
        .is_file()
        .then(|| executable.to_path_buf())
        .ok_or(UpdateError::NotInstalled)
}

pub(crate) fn staging_directory(_installed: &Path) -> PathBuf {
    std::env::temp_dir().join(STAGING)
}

pub(crate) fn install(
    package: &Path,
    _installed: &Path,
    _staging: &Path,
) -> Result<(), UpdateError> {
    if !package.is_file() {
        return Err(UpdateError::MissingPayload(ASSET));
    }
    Ok(())
}

pub(crate) fn relaunch(package: &Path, _installed: &Path) -> Result<(), UpdateError> {
    Command::new(package).args(SILENT_INSTALL).spawn()?;
    Ok(())
}
