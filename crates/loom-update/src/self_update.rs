use std::fs;
use std::path::{Path, PathBuf};

use loom_domain::UpdateChannel;

use crate::error::UpdateError;
use crate::github::GithubReleases;
use crate::platform;
use crate::release::{AvailableUpdate, PreparedUpdate};
use crate::version::AppVersion;

const RELEASES_URL: &str = "https://api.github.com/repos/raloonsoc/loom/releases";

pub struct SelfUpdate {
    releases: GithubReleases,
    asset_name: &'static str,
    installed: PathBuf,
    staging: PathBuf,
}

impl SelfUpdate {
    /// # Errors
    ///
    /// Returns [`UpdateError::Unsupported`] on platforms without release builds and
    /// [`UpdateError::NotInstalled`] when the running executable is not an installed copy.
    pub fn new(current: AppVersion, executable: &Path) -> Result<Self, UpdateError> {
        let asset_name = platform::ASSET_NAME.ok_or(UpdateError::Unsupported)?;
        let installed = platform::installed_copy(executable)?;
        Ok(Self {
            releases: GithubReleases::new(RELEASES_URL, current, asset_name),
            asset_name,
            staging: platform::staging_directory(&installed),
            installed,
        })
    }

    /// # Errors
    ///
    /// Returns [`UpdateError`] when GitHub cannot be reached or its answer cannot be read.
    pub fn check(&self, channel: UpdateChannel) -> Result<Option<AvailableUpdate>, UpdateError> {
        self.releases.check(channel)
    }

    /// # Errors
    ///
    /// Returns [`UpdateError`] when the download fails, does not match its digest, or the
    /// installed copy cannot be replaced; the installed copy is left as it was.
    #[tracing::instrument(skip_all, fields(version = %update.version))]
    pub fn prepare(&self, update: &AvailableUpdate) -> Result<PreparedUpdate, UpdateError> {
        if self.staging.exists() {
            fs::remove_dir_all(&self.staging)?;
        }
        fs::create_dir_all(&self.staging)?;
        let package = self.staging.join(self.asset_name);
        self.releases.download(update, &package)?;
        platform::install(&package, &self.installed, &self.staging)?;
        tracing::info!("update prepared");
        Ok(PreparedUpdate {
            version: update.version,
            package,
        })
    }

    /// # Errors
    ///
    /// Returns [`UpdateError`] when the updated Loom cannot be started.
    pub fn apply(&self, prepared: &PreparedUpdate) -> Result<(), UpdateError> {
        tracing::info!(version = %prepared.version, "relaunching into the update");
        platform::relaunch(&prepared.package, &self.installed)
    }
}
