use std::fmt::Write;

use loom_domain::Credentials;
use md5::{Digest, Md5};

use crate::SubsonicError;

const USERNAME_PARAM: &str = "u";
const TOKEN_PARAM: &str = "t";
const SALT_PARAM: &str = "s";
const PASSWORD_PARAM: &str = "p";

const SALT_BYTES: usize = 16;
const PASSWORD_ENCODING_PREFIX: &str = "enc:";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AuthMethod {
    Token,
    LegacyPassword,
}

impl AuthMethod {
    pub(crate) fn query_parameters(
        self,
        credentials: &Credentials,
    ) -> Result<Vec<(&'static str, String)>, SubsonicError> {
        let mut parameters = vec![(USERNAME_PARAM, credentials.username.clone())];

        match self {
            Self::Token => {
                let salt = fresh_salt()?;
                let salt_hex = hex_encode(&salt);
                let token = token_hex(credentials.expose_password(), &salt_hex);
                parameters.push((SALT_PARAM, salt_hex));
                parameters.push((TOKEN_PARAM, token));
            }
            Self::LegacyPassword => {
                let encoded = hex_encode(credentials.expose_password().as_bytes());
                parameters.push((
                    PASSWORD_PARAM,
                    format!("{PASSWORD_ENCODING_PREFIX}{encoded}"),
                ));
            }
        }

        Ok(parameters)
    }
}

fn fresh_salt() -> Result<[u8; SALT_BYTES], SubsonicError> {
    let mut salt = [0_u8; SALT_BYTES];
    getrandom::fill(&mut salt)?;
    Ok(salt)
}

fn token_hex(password: &str, salt: &str) -> String {
    let mut hasher = Md5::new();
    hasher.update(password.as_bytes());
    hasher.update(salt.as_bytes());
    hex_encode(hasher.finalize().as_slice())
}

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut encoded, byte| {
        let _ = write!(encoded, "{byte:02x}");
        encoded
    })
}
