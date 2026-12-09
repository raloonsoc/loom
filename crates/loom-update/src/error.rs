use thiserror::Error;

use crate::digest::InvalidDigest;
use crate::version::InvalidVersion;

#[derive(Debug, Error)]
pub enum UpdateError {
    #[error("the request to GitHub failed: {0}")]
    Request(#[from] ureq::Error),
    #[error("the release payload is malformed: {0}")]
    Payload(#[from] serde_json::Error),
    #[error(transparent)]
    Version(#[from] InvalidVersion),
    #[error(transparent)]
    Digest(#[from] InvalidDigest),
    #[error("the release asset `{0}` has no published digest")]
    MissingDigest(String),
    #[error("the download does not match the digest published for it")]
    DigestMismatch,
    #[error("the update archive does not contain `{0}`")]
    MissingPayload(&'static str),
    #[error("Loom is not running from an installed copy that can be replaced")]
    NotInstalled,
    #[error("updating Loom is not supported on this platform")]
    Unsupported,
    #[error("an update file could not be written: {0}")]
    Io(#[from] std::io::Error),
}
