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
    assets: Vec<GithubAsset>,
}

#[derive(Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
    digest: Option<String>,
}

pub(crate) fn newer_release(
    payload: &str,
    current: AppVersion,
    asset_name: &str,
) -> Result<Option<AvailableUpdate>, UpdateError> {
    let release: GithubRelease = serde_json::from_str(payload)?;
    let version: AppVersion = release.tag_name.parse()?;
    if version <= current {
        return Ok(None);
    }
    let Some(asset) = release
        .assets
        .into_iter()
        .find(|asset| asset.name == asset_name)
    else {
        return Ok(None);
    };
    let digest = asset
        .digest
        .ok_or_else(|| UpdateError::MissingDigest(asset.name))?
        .parse()?;
    Ok(Some(AvailableUpdate {
        version,
        download_url: asset.browser_download_url,
        digest,
    }))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::{AvailableUpdate, newer_release};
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

    #[test]
    fn refuses_an_asset_without_a_digest() {
        let payload = release_payload("v0.2.0", DOWNLOAD_URL, None);

        let update = newer_release(&payload, CURRENT, ASSET);

        assert!(matches!(update, Err(UpdateError::MissingDigest(name)) if name == ASSET));
    }
}
