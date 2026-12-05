use std::str::FromStr;

use thiserror::Error;

const HTTP_SCHEME: &str = "http";
const HTTPS_SCHEME: &str = "https";
const SCHEME_SEPARATOR: &str = "://";
const TRAILING_SLASH: char = '/';

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ServerUrlError {
    #[error("server URL must not be empty")]
    Empty,
    #[error("server URL must use the http or https scheme")]
    UnsupportedScheme,
    #[error("server URL must include a host")]
    MissingHost,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ServerUrl(String);

impl ServerUrl {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for ServerUrl {
    type Error = ServerUrlError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        let value = value.trim();
        if value.is_empty() {
            return Err(ServerUrlError::Empty);
        }

        let Some((scheme, host)) = value.split_once(SCHEME_SEPARATOR) else {
            return Err(ServerUrlError::UnsupportedScheme);
        };
        if !scheme.eq_ignore_ascii_case(HTTP_SCHEME) && !scheme.eq_ignore_ascii_case(HTTPS_SCHEME) {
            return Err(ServerUrlError::UnsupportedScheme);
        }
        let host = host.trim_end_matches(TRAILING_SLASH);
        if host.is_empty() {
            return Err(ServerUrlError::MissingHost);
        }

        Ok(Self(format!("{scheme}{SCHEME_SEPARATOR}{host}")))
    }
}

impl TryFrom<&str> for ServerUrl {
    type Error = ServerUrlError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::try_from(value.to_owned())
    }
}

impl FromStr for ServerUrl {
    type Err = ServerUrlError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::try_from(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty_server_url() {
        assert!(matches!(
            ServerUrl::try_from(""),
            Err(ServerUrlError::Empty)
        ));
    }

    #[test]
    fn rejects_non_http_schemes() {
        assert!(matches!(
            ServerUrl::try_from("ftp://example.com"),
            Err(ServerUrlError::UnsupportedScheme)
        ));
        assert!(matches!(
            ServerUrl::try_from("example.com"),
            Err(ServerUrlError::UnsupportedScheme)
        ));
    }

    #[test]
    fn rejects_a_missing_host() {
        assert!(matches!(
            ServerUrl::try_from("http://"),
            Err(ServerUrlError::MissingHost)
        ));
    }

    #[test]
    fn trims_trailing_slashes() -> Result<(), ServerUrlError> {
        let server = ServerUrl::try_from("http://example.com///")?;

        assert_eq!(server.as_str(), "http://example.com");

        Ok(())
    }
}
