use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::error::UpdateError;
use crate::swap::{replace, unpack};

pub(crate) const ASSET_NAME: Option<&str> = Some("Loom-macos-universal.tar.gz");
const BUNDLE_EXTENSION: &str = "app";
const EXECUTABLE_DEPTH_IN_BUNDLE: usize = 3;
const STAGING: &str = ".loom-update";
const UNPACKED: &str = "unpacked";
const PREVIOUS: &str = "previous.app";
const PAYLOAD: &str = "Loom.app";
const OPEN: &str = "/usr/bin/open";
const NEW_INSTANCE: &str = "-n";

pub(crate) fn installed_copy(executable: &Path) -> Result<PathBuf, UpdateError> {
    executable
        .ancestors()
        .nth(EXECUTABLE_DEPTH_IN_BUNDLE)
        .filter(|bundle| {
            bundle
                .extension()
                .is_some_and(|extension| extension == BUNDLE_EXTENSION)
        })
        .map(Path::to_path_buf)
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
    Command::new(OPEN)
        .arg(NEW_INSTANCE)
        .arg(installed)
        .spawn()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::installed_copy;
    use crate::error::UpdateError;

    #[test]
    fn finds_the_bundle_that_holds_the_running_executable() {
        let bundle = installed_copy(Path::new("/Applications/Loom.app/Contents/MacOS/loom"));

        assert_eq!(
            bundle.ok().as_deref(),
            Some(Path::new("/Applications/Loom.app"))
        );
    }

    #[test]
    fn refuses_to_update_a_binary_outside_an_app_bundle() {
        let bundle = installed_copy(Path::new("/src/loom/target/release/loom"));

        assert!(matches!(bundle, Err(UpdateError::NotInstalled)));
    }
}
