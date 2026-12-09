use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::error::UpdateError;
use crate::swap::{replace, unpack};

pub(crate) const ASSET_NAME: Option<&str> = Some("Loom-linux-x86_64.tar.gz");
const STAGING: &str = ".loom-update";
const UNPACKED: &str = "unpacked";
const PREVIOUS: &str = "previous";
const PAYLOAD: &str = "loom/loom";

pub(crate) fn installed_copy(executable: &Path) -> Result<PathBuf, UpdateError> {
    executable
        .is_file()
        .then(|| executable.to_path_buf())
        .ok_or(UpdateError::NotInstalled)
}

pub(crate) fn staging_directory(installed: &Path) -> PathBuf {
    installed.with_file_name(STAGING)
}

pub(crate) fn install(package: &Path, installed: &Path, staging: &Path) -> Result<(), UpdateError> {
    let unpacked = staging.join(UNPACKED);
    unpack(package, &unpacked)?;
    replace(
        installed,
        &unpacked.join(PAYLOAD),
        &staging.join(PREVIOUS),
        PAYLOAD,
    )?;
    if let Err(error) = fs::remove_dir_all(staging) {
        tracing::warn!(%error, "could not remove the update staging folder");
    }
    Ok(())
}

pub(crate) fn relaunch(_package: &Path, installed: &Path) -> Result<(), UpdateError> {
    Command::new(installed).spawn()?;
    Ok(())
}
