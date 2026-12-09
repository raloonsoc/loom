use std::fmt;
use std::str::FromStr;

use sha2::{Digest, Sha256};
use thiserror::Error;

const ALGORITHM_PREFIX: &str = "sha256:";
const DIGEST_BYTES: usize = 32;
const HEX_RADIX: u32 = 16;
const HEX_PAIR: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("`{0}` is not a SHA-256 digest")]
pub struct InvalidDigest(String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Sha256Digest([u8; DIGEST_BYTES]);

impl Sha256Digest {
    #[must_use]
    pub fn of(bytes: &[u8]) -> Self {
        Self::from(Sha256::new_with_prefix(bytes))
    }
}

impl From<Sha256> for Sha256Digest {
    fn from(hasher: Sha256) -> Self {
        Self(hasher.finalize().into())
    }
}

impl FromStr for Sha256Digest {
    type Err = InvalidDigest;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let invalid = || InvalidDigest(text.to_owned());
        let hex = text.strip_prefix(ALGORITHM_PREFIX).ok_or_else(invalid)?;
        if hex.len() != DIGEST_BYTES * HEX_PAIR {
            return Err(invalid());
        }
        let mut bytes = [0; DIGEST_BYTES];
        for (byte, pair) in bytes.iter_mut().zip(hex.as_bytes().chunks(HEX_PAIR)) {
            let pair = std::str::from_utf8(pair).map_err(|_| invalid())?;
            *byte = u8::from_str_radix(pair, HEX_RADIX).map_err(|_| invalid())?;
        }
        Ok(Self(bytes))
    }
}

impl fmt::Display for Sha256Digest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(ALGORITHM_PREFIX)?;
        self.0
            .iter()
            .try_for_each(|byte| write!(formatter, "{byte:02x}"))
    }
}

#[cfg(test)]
mod tests {
    use super::{InvalidDigest, Sha256Digest};

    const EMPTY_DIGEST: &str =
        "sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

    #[test]
    fn reads_the_digest_github_publishes_for_an_asset() {
        assert_eq!(EMPTY_DIGEST.parse(), Ok(Sha256Digest::of(b"")));
    }

    #[test]
    fn writes_the_digest_back_in_the_same_form() {
        assert_eq!(Sha256Digest::of(b"").to_string(), EMPTY_DIGEST);
    }

    #[test]
    fn rejects_other_algorithms_and_malformed_hex() {
        let truncated = &EMPTY_DIGEST[..EMPTY_DIGEST.len() - 1];
        let not_hex = EMPTY_DIGEST.replace('e', "z");
        let sha512 = EMPTY_DIGEST.replace("sha256", "sha512");
        for text in [truncated, not_hex.as_str(), sha512.as_str()] {
            assert_eq!(
                text.parse::<Sha256Digest>(),
                Err(InvalidDigest(text.to_owned()))
            );
        }
    }
}
