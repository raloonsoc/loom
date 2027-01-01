use std::fmt::Write;

use loom_domain::{AuthenticatedUrl, Credentials, Secret};
use md5::{Digest, Md5};

use crate::SubsonicError;

const USERNAME_PARAM: &str = "u";
const TOKEN_PARAM: &str = "t";
const SALT_PARAM: &str = "s";
const PASSWORD_PARAM: &str = "p";
const API_KEY_PARAM: &str = "apiKey";

const SALT_BYTES: usize = 16;
const PASSWORD_ENCODING_PREFIX: &str = "enc:";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AuthMethod {
    Token,
    LegacyPassword,
    ApiKey,
}

#[derive(Clone)]
pub(crate) enum Authentication {
    Token { username: String, password: Secret },
    LegacyPassword { username: String, password: Secret },
    ApiKey(Secret),
}

impl From<Credentials> for Authentication {
    fn from(credentials: Credentials) -> Self {
        match credentials {
            Credentials::Password { username, password } => Self::Token { username, password },
            Credentials::ApiKey(key) => Self::ApiKey(key),
        }
    }
}

impl Authentication {
    pub(crate) const fn method(&self) -> AuthMethod {
        match self {
            Self::Token { .. } => AuthMethod::Token,
            Self::LegacyPassword { .. } => AuthMethod::LegacyPassword,
            Self::ApiKey(_) => AuthMethod::ApiKey,
        }
    }

    pub(crate) fn legacy_fallback(&self) -> Option<Self> {
        match self {
            Self::Token { username, password } => Some(Self::LegacyPassword {
                username: username.clone(),
                password: password.clone(),
            }),
            Self::LegacyPassword { .. } | Self::ApiKey(_) => None,
        }
    }

    pub(crate) fn username(&self) -> Option<&str> {
        match self {
            Self::Token { username, .. } | Self::LegacyPassword { username, .. } => Some(username),
            Self::ApiKey(_) => None,
        }
    }

    pub(crate) fn authenticate(
        &self,
        url: AuthenticatedUrl,
    ) -> Result<AuthenticatedUrl, SubsonicError> {
        match self {
            Self::Token { username, password } => {
                let salt_hex = hex_encode(&fresh_salt()?);
                let token = token_hex(password.expose(), &salt_hex);

                Ok(url
                    .with_secret(USERNAME_PARAM, username.as_str())
                    .with_secret(SALT_PARAM, salt_hex)
                    .with_secret(TOKEN_PARAM, token))
            }
            Self::LegacyPassword { username, password } => {
                let encoded = hex_encode(password.expose().as_bytes());

                Ok(url
                    .with_secret(USERNAME_PARAM, username.as_str())
                    .with_secret(
                        PASSWORD_PARAM,
                        format!("{PASSWORD_ENCODING_PREFIX}{encoded}"),
                    ))
            }
            Self::ApiKey(key) => Ok(url.with_secret(API_KEY_PARAM, key.expose())),
        }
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
