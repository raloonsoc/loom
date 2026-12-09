use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::digest::Sha256Digest;
use crate::error::UpdateError;
use crate::release::{AvailableUpdate, newer_release};
use crate::version::AppVersion;

const ACCEPT: &str = "Accept";
const GITHUB_JSON: &str = "application/vnd.github+json";
const USER_AGENT: &str = "User-Agent";
const NOT_FOUND: u16 = 404;

pub(crate) struct GithubReleases {
    agent: ureq::Agent,
    latest_release_url: String,
    current: AppVersion,
    asset_name: &'static str,
}

impl GithubReleases {
    pub(crate) fn new(
        latest_release_url: impl Into<String>,
        current: AppVersion,
        asset_name: &'static str,
    ) -> Self {
        Self {
            agent: ureq::Agent::new_with_defaults(),
            latest_release_url: latest_release_url.into(),
            current,
            asset_name,
        }
    }

    #[tracing::instrument(skip_all, fields(current = %self.current))]
    pub(crate) fn check(&self) -> Result<Option<AvailableUpdate>, UpdateError> {
        let response = self
            .agent
            .get(&self.latest_release_url)
            .header(ACCEPT, GITHUB_JSON)
            .header(USER_AGENT, format!("Loom/{}", self.current))
            .call();
        let payload = match response {
            Ok(response) => response.into_body().read_to_string()?,
            Err(ureq::Error::StatusCode(NOT_FOUND)) => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        newer_release(&payload, self.current, self.asset_name)
    }

    #[tracing::instrument(skip_all, fields(version = %update.version))]
    pub(crate) fn download(
        &self,
        update: &AvailableUpdate,
        destination: &Path,
    ) -> Result<(), UpdateError> {
        let response = self.agent.get(&update.download_url).call()?;
        let mut body = response.into_body().into_reader();
        let mut file = Hashing::new(File::create(destination)?);
        io::copy(&mut body, &mut file)?;
        let (file, digest) = file.finish();
        if digest != update.digest {
            drop(file);
            fs::remove_file(destination)?;
            return Err(UpdateError::DigestMismatch);
        }
        file.sync_all()?;
        Ok(())
    }
}

struct Hashing<W> {
    inner: W,
    hasher: Sha256,
}

impl<W> Hashing<W> {
    fn new(inner: W) -> Self {
        Self {
            inner,
            hasher: Sha256::new(),
        }
    }

    fn finish(self) -> (W, Sha256Digest) {
        (self.inner, Sha256Digest::from(self.hasher))
    }
}

impl<W: Write> Write for Hashing<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let written = self.inner.write(bytes)?;
        self.hasher.update(&bytes[..written]);
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::GithubReleases;
    use crate::digest::Sha256Digest;
    use crate::error::UpdateError;
    use crate::release::AvailableUpdate;
    use crate::release::tests::{ASSET, release_payload};
    use crate::version::AppVersion;

    const LATEST_PATH: &str = "/repos/raloonsoc/loom/releases/latest";
    const ASSET_PATH: &str = "/download/Loom-macos-universal.tar.gz";
    const ARCHIVE: &[u8] = b"a release archive";
    const CURRENT: AppVersion = AppVersion::new(0, 1, 0);

    fn releases(server: &mockito::Server) -> GithubReleases {
        GithubReleases::new(format!("{}{LATEST_PATH}", server.url()), CURRENT, ASSET)
    }

    fn update(server: &mockito::Server, digest: Sha256Digest) -> AvailableUpdate {
        AvailableUpdate {
            version: AppVersion::new(0, 2, 0),
            download_url: format!("{}{ASSET_PATH}", server.url()),
            digest,
        }
    }

    fn scratch_file(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("loom-update-{}-{name}", std::process::id()))
    }

    #[test]
    fn finds_the_newer_release_published_on_github() {
        let mut server = mockito::Server::new();
        let digest = Sha256Digest::of(ARCHIVE);
        let url = format!("{}{ASSET_PATH}", server.url());
        let latest = server
            .mock("GET", LATEST_PATH)
            .match_header("accept", "application/vnd.github+json")
            .with_body(release_payload("v0.2.0", &url, Some(&digest)))
            .create();

        let found = releases(&server).check();

        latest.assert();
        assert!(matches!(found, Ok(Some(update)) if update.version == AppVersion::new(0, 2, 0)));
    }

    #[test]
    fn reports_no_update_while_the_repository_has_no_release() {
        let mut server = mockito::Server::new();
        let _latest = server.mock("GET", LATEST_PATH).with_status(404).create();

        assert!(matches!(releases(&server).check(), Ok(None)));
    }

    #[test]
    fn keeps_a_download_that_matches_the_published_digest() {
        let mut server = mockito::Server::new();
        let _asset = server.mock("GET", ASSET_PATH).with_body(ARCHIVE).create();
        let destination = scratch_file("verified");

        let downloaded =
            releases(&server).download(&update(&server, Sha256Digest::of(ARCHIVE)), &destination);

        assert!(downloaded.is_ok());
        assert_eq!(fs::read(&destination).ok().as_deref(), Some(ARCHIVE));
        let _ = fs::remove_file(destination);
    }

    #[test]
    fn rejects_and_deletes_a_download_whose_digest_does_not_match() {
        let mut server = mockito::Server::new();
        let _asset = server
            .mock("GET", ASSET_PATH)
            .with_body(b"a tampered archive")
            .create();
        let destination = scratch_file("tampered");

        let downloaded =
            releases(&server).download(&update(&server, Sha256Digest::of(ARCHIVE)), &destination);

        assert!(matches!(downloaded, Err(UpdateError::DigestMismatch)));
        assert!(!destination.exists(), "the tampered file is deleted");
    }
}
