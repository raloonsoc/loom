use std::path::PathBuf;

use serde::Deserialize;

use crate::digest::Sha256Digest;
use crate::error::UpdateError;
use crate::version::AppVersion;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvailableUpdate {
    pub version: AppVersion,
    pub download_url: String,
    pub digest: Sha256Digest,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedUpdate {
    pub version: AppVersion,
    pub package: PathBuf,
}

#[derive(Deserialize)]
struct GithubRelease {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    assets: Vec<GithubAsset>,
}

#[derive(Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
    digest: Option<String>,
}

struct Candidate {
    version: AppVersion,
    asset: GithubAsset,
}

impl Candidate {
    fn into_update(self) -> Result<AvailableUpdate, UpdateError> {
        let digest = self
            .asset
            .digest
            .ok_or_else(|| UpdateError::MissingDigest(self.asset.name))?
            .parse()?;
        Ok(AvailableUpdate {
            version: self.version,
            download_url: self.asset.browser_download_url,
            digest,
        })
    }
}

impl GithubRelease {
    fn newer_than(
        self,
        current: AppVersion,
        asset_name: &str,
        version: AppVersion,
    ) -> Option<Candidate> {
        if self.draft || version <= current {
            return None;
        }
        let asset = self
            .assets
            .into_iter()
            .find(|asset| asset.name == asset_name)?;
        Some(Candidate { version, asset })
    }
}

pub(crate) fn newer_release(
    payload: &str,
    current: AppVersion,
    asset_name: &str,
) -> Result<Option<AvailableUpdate>, UpdateError> {
    let release: GithubRelease = serde_json::from_str(payload)?;
    let version: AppVersion = release.tag_name.parse()?;
    if release.prerelease || version.is_nightly() {
        return Ok(None);
    }
    release
        .newer_than(current, asset_name, version)
        .map(Candidate::into_update)
        .transpose()
}

pub(crate) fn newest_release(
    payload: &str,
    current: AppVersion,
    asset_name: &str,
) -> Result<Option<AvailableUpdate>, UpdateError> {
    let releases: Vec<serde_json::Value> = serde_json::from_str(payload)?;
    releases
        .into_iter()
        .filter_map(|release| serde_json::from_value::<GithubRelease>(release).ok())
        .filter_map(|release| {
            let version: AppVersion = release.tag_name.parse().ok()?;
            if release.prerelease && !version.is_nightly() {
                return None;
            }
            release.newer_than(current, asset_name, version)
        })
        .max_by_key(|candidate| candidate.version)
        .map(Candidate::into_update)
        .transpose()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::{AvailableUpdate, newer_release, newest_release};
    use crate::digest::Sha256Digest;
    use crate::error::UpdateError;
    use crate::version::AppVersion;

    pub(crate) const ASSET: &str = "Loom-macos-universal.tar.gz";
    const OTHER_ASSET: &str = "Loom-linux-x86_64.tar.gz";
    const DOWNLOAD_URL: &str =
        "https://github.com/raloonsoc/loom/releases/download/v0.2.0/Loom-macos-universal.tar.gz";
    const CURRENT: AppVersion = AppVersion::new(0, 1, 0);

    pub(crate) fn release_payload(tag: &str, url: &str, digest: Option<&Sha256Digest>) -> String {
        let digest = digest.map_or_else(|| "null".to_owned(), |digest| format!("\"{digest}\""));
        format!(
            r#"{{
                "url": "https://api.github.com/repos/raloonsoc/loom/releases/1",
                "tag_name": "{tag}",
                "name": "Loom {tag}",
                "draft": false,
                "prerelease": false,
                "assets": [
                    {{
                        "name": "{OTHER_ASSET}",
                        "content_type": "application/gzip",
                        "size": 1024,
                        "digest": "sha256:0000000000000000000000000000000000000000000000000000000000000000",
                        "browser_download_url": "https://example.com/{OTHER_ASSET}"
                    }},
                    {{
                        "name": "{ASSET}",
                        "content_type": "application/gzip",
                        "size": 2048,
                        "digest": {digest},
                        "browser_download_url": "{url}"
                    }}
                ]
            }}"#
        )
    }

    #[test]
    fn offers_a_newer_release_with_the_asset_for_this_platform() {
        let digest = Sha256Digest::of(b"loom");
        let payload = release_payload("v0.2.0", DOWNLOAD_URL, Some(&digest));

        let update = newer_release(&payload, CURRENT, ASSET);

        assert!(matches!(
            update,
            Ok(Some(AvailableUpdate { version, ref download_url, digest: found }))
                if version == AppVersion::new(0, 2, 0) && download_url == DOWNLOAD_URL && found == digest
        ));
    }

    #[test]
    fn ignores_the_same_or_an_older_release() {
        let digest = Sha256Digest::of(b"loom");
        for tag in ["v0.1.0", "v0.0.9"] {
            let payload = release_payload(tag, DOWNLOAD_URL, Some(&digest));
            assert!(matches!(newer_release(&payload, CURRENT, ASSET), Ok(None)));
        }
    }

    #[test]
    fn ignores_a_release_without_an_asset_for_this_platform() {
        let payload = release_payload("v0.2.0", DOWNLOAD_URL, None);

        let update = newer_release(&payload, CURRENT, "Loom-windows-arm64-setup.exe");

        assert!(matches!(update, Ok(None)));
    }

    fn entry(tag: &str, flags: &str) -> String {
        let digest = Sha256Digest::of(b"loom");
        format!(
            r#"{{"tag_name":"{tag}",{flags}"assets":[{{"name":"{ASSET}","digest":"{digest}","browser_download_url":"https://example.com/{tag}"}}]}}"#
        )
    }

    fn listing(entries: &[String]) -> String {
        format!("[{}]", entries.join(","))
    }

    fn version(text: &str) -> AppVersion {
        text.parse()
            .unwrap_or_else(|_| unreachable!("the test version is valid"))
    }

    fn offered(entries: &[String], current: &str) -> Option<String> {
        newest_release(&listing(entries), version(current), ASSET)
            .unwrap_or_else(|_| unreachable!("the listing is readable"))
            .map(|update| update.version.to_string())
    }

    const PRERELEASE: &str = r#""prerelease":true,"#;
    const DRAFT: &str = r#""draft":true,"#;

    #[test]
    fn stable_never_offers_a_nightly() {
        for (tag, flags) in [
            ("v0.2.1-nightly.20261227", PRERELEASE),
            ("v0.2.1-nightly.20261227", ""),
            ("v0.2.1", PRERELEASE),
            ("v0.2.1", DRAFT),
        ] {
            let payload = entry(tag, flags);

            let update = newer_release(&payload, CURRENT, ASSET);

            assert!(matches!(update, Ok(None)), "{tag} {flags}");
        }
    }

    #[test]
    fn nightly_chooses_the_highest_version_whatever_the_list_order() {
        let entries = [
            entry("v0.2.1-nightly.20261228", PRERELEASE),
            entry("v0.2.1-nightly.20261230", PRERELEASE),
            entry("v0.2.0", ""),
            entry("v0.2.1-nightly.20261229", PRERELEASE),
        ];

        assert_eq!(
            offered(&entries, "0.2.0").as_deref(),
            Some("0.2.1-nightly.20261230")
        );
    }

    #[test]
    fn nightly_offers_a_stable_release_newer_than_the_installed_nightly() {
        let entries = [
            entry("v0.2.1-nightly.20261227", PRERELEASE),
            entry("v0.2.1", ""),
        ];

        assert_eq!(
            offered(&entries, "0.2.1-nightly.20261227").as_deref(),
            Some("0.2.1")
        );
    }

    #[test]
    fn an_installed_nightly_is_never_offered_an_older_or_equal_version() {
        let entries = [
            entry("v0.2.0", ""),
            entry("v0.2.1-nightly.20261226", PRERELEASE),
            entry("v0.2.1-nightly.20261227", PRERELEASE),
        ];

        assert_eq!(offered(&entries, "0.2.1-nightly.20261227"), None);
        assert!(matches!(
            newer_release(
                &entry("v0.2.0", ""),
                version("0.2.1-nightly.20261227"),
                ASSET
            ),
            Ok(None)
        ));
    }

    #[test]
    fn nightly_skips_drafts_malformed_releases_and_other_platforms() {
        let entries = [
            entry("v0.9.0", DRAFT),
            entry("v0.8.0", PRERELEASE),
            entry("continuous", ""),
            entry("v0.7.0-rc.1", PRERELEASE),
            r#"{"tag_name":"v0.6.0"}"#.to_owned(),
            r#"{"tag_name":null,"assets":[]}"#.to_owned(),
            r#"{"tag_name":"v0.5.0","assets":[]}"#.to_owned(),
            "42".to_owned(),
            entry("v0.2.1-nightly.20261227", PRERELEASE),
        ];

        assert_eq!(
            offered(&entries, "0.2.0").as_deref(),
            Some("0.2.1-nightly.20261227")
        );
    }

    #[test]
    fn nightly_refuses_the_chosen_asset_without_a_digest() {
        let payload = listing(&[release_payload("v0.2.0", DOWNLOAD_URL, None)]);

        let update = newest_release(&payload, CURRENT, ASSET);

        assert!(matches!(update, Err(UpdateError::MissingDigest(name)) if name == ASSET));
    }

    #[test]
    fn refuses_an_asset_without_a_digest() {
        let payload = release_payload("v0.2.0", DOWNLOAD_URL, None);

        let update = newer_release(&payload, CURRENT, ASSET);

        assert!(matches!(update, Err(UpdateError::MissingDigest(name)) if name == ASSET));
    }
}
