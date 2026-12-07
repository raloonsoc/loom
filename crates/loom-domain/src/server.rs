use std::fmt;
use std::str::FromStr;

use thiserror::Error;

use crate::credentials::Credentials;
use crate::id::{MusicFolderId, ServerId};
use crate::server_url::ServerUrl;

const PASSWORD_NAME: &str = "password";
const API_KEY_NAME: &str = "api-key";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Server {
    pub id: ServerId,
    pub url: ServerUrl,
    pub username: String,
    pub credential_kind: CredentialKind,
    pub music_folder: Option<MusicFolderId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CredentialKind {
    #[default]
    Password,
    ApiKey,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("unknown credential kind {0:?}")]
pub struct UnknownCredentialKind(String);

impl From<&Credentials> for CredentialKind {
    fn from(credentials: &Credentials) -> Self {
        match credentials {
            Credentials::Password { .. } => Self::Password,
            Credentials::ApiKey(_) => Self::ApiKey,
        }
    }
}

impl fmt::Display for CredentialKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Password => PASSWORD_NAME,
            Self::ApiKey => API_KEY_NAME,
        })
    }
}

impl FromStr for CredentialKind {
    type Err = UnknownCredentialKind;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text {
            PASSWORD_NAME => Ok(Self::Password),
            API_KEY_NAME => Ok(Self::ApiKey),
            unknown => Err(UnknownCredentialKind(unknown.to_owned())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{CredentialKind, UnknownCredentialKind};
    use crate::Credentials;

    #[test]
    fn round_trips_every_kind_through_its_stored_name() {
        for kind in [CredentialKind::Password, CredentialKind::ApiKey] {
            assert_eq!(kind.to_string().parse(), Ok(kind));
        }
    }

    #[test]
    fn rejects_an_unknown_stored_name() {
        assert_eq!(
            "ldap".parse::<CredentialKind>(),
            Err(UnknownCredentialKind("ldap".to_owned()))
        );
    }

    #[test]
    fn derives_the_kind_from_the_credentials() {
        assert_eq!(
            CredentialKind::from(&Credentials::new("alice", "hunter2")),
            CredentialKind::Password
        );
        assert_eq!(
            CredentialKind::from(&Credentials::api_key("nd-key")),
            CredentialKind::ApiKey
        );
    }
}
