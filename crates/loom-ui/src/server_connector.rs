mod subsonic;
mod track_source;

use std::sync::Arc;

use loom_cache::CacheError;
use loom_domain::{Credentials, LibraryCopy, Server, ServerUrl};
use loom_subsonic::{ErrorCode, RequestError, SubsonicError};
use thiserror::Error;

pub use subsonic::SubsonicConnector;

use crate::kept_covers::KeptCovers;
use crate::kept_library::KeptLibrary;
use crate::listening_history::ListeningHistory;
use crate::lyrics_index::LyricsIndex;
use crate::music_library::MusicLibrary;
use crate::playback::Playback;
use crate::playlist_covers::PlaylistCovers;
use crate::playlist_sorts::PlaylistSorts;
use crate::scrobble_backlog::ScrobbleBacklog;

pub struct Session {
    pub server: Server,
    pub library: Arc<dyn MusicLibrary>,
    pub playback: Option<Playback>,
    pub backlog: Arc<dyn ScrobbleBacklog>,
    pub history: Arc<dyn ListeningHistory>,
    pub lyrics: Arc<dyn LyricsIndex>,
    pub playlist_covers: Arc<dyn PlaylistCovers>,
    pub playlist_sorts: Arc<dyn PlaylistSorts>,
    pub kept: KeptLibrary,
    pub covers: Option<KeptCovers>,
    pub copy: LibraryCopy,
    pub link: ServerLink,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServerLink {
    Connected,
    Connecting,
    Unreachable,
}

pub trait ServerConnector: Send + Sync {
    /// # Errors
    ///
    /// Returns [`ConnectError`] when the server cannot be reached, rejects the
    /// credentials, is not a Subsonic server, or cannot be saved.
    fn connect(&self, url: ServerUrl, credentials: Credentials) -> Result<Session, ConnectError>;

    /// # Errors
    ///
    /// Returns [`ConnectError`] when the saved password is missing or, with no
    /// copy of the library on this computer, when the server cannot be reached
    /// or rejects it.
    fn resume(&self, server: Server) -> Result<Session, ConnectError>;

    /// # Errors
    ///
    /// Returns [`CacheError`] when the saved server or its password cannot be
    /// removed.
    fn forget(&self, server: &Server) -> Result<(), CacheError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ConnectError {
    #[error("The server rejected these credentials. Check them and try again.")]
    WrongCredentials,
    #[error("The server rejected this API key. Check it or create a new one on the server.")]
    InvalidApiKey,
    #[error("The server doesn't accept this sign-in method. Try a password or an API key instead.")]
    UnsupportedSignIn,
    #[error("The server didn't answer. Check the address and your connection.")]
    Unreachable,
    #[error("This address doesn't look like a Subsonic server.")]
    NotSubsonic,
    #[error("This server's Subsonic version is not compatible with Loom.")]
    Incompatible,
    #[error("The server refused the connection.")]
    Rejected,
    #[error("Connected, but the server could not be saved on this device.")]
    NotSaved,
    #[error("The saved password or API key for this server is missing. Connect to it again.")]
    PasswordMissing,
}

impl ConnectError {
    pub(crate) const fn may_pass(self) -> bool {
        match self {
            Self::Unreachable | Self::NotSubsonic | Self::Rejected => true,
            Self::WrongCredentials
            | Self::InvalidApiKey
            | Self::UnsupportedSignIn
            | Self::Incompatible
            | Self::NotSaved
            | Self::PasswordMissing => false,
        }
    }
}

impl From<SubsonicError> for ConnectError {
    fn from(error: SubsonicError) -> Self {
        match error {
            SubsonicError::Server { code, .. } => code.into(),
            SubsonicError::Request(request) => request.into(),
            SubsonicError::MalformedResponse(_)
            | SubsonicError::InvalidId(_)
            | SubsonicError::InvalidQueue(_) => Self::NotSubsonic,
            SubsonicError::Salt(_) => Self::Rejected,
        }
    }
}

impl From<ErrorCode> for ConnectError {
    fn from(code: ErrorCode) -> Self {
        match code {
            ErrorCode::WrongCredentials | ErrorCode::NotAuthorized => Self::WrongCredentials,
            ErrorCode::InvalidApiKey => Self::InvalidApiKey,
            ErrorCode::AuthenticationMechanismNotSupported => Self::UnsupportedSignIn,
            ErrorCode::ClientMustUpgrade | ErrorCode::ServerMustUpgrade => Self::Incompatible,
            ErrorCode::Generic
            | ErrorCode::MissingParameter
            | ErrorCode::TokenAuthenticationNotSupported
            | ErrorCode::ConflictingAuthenticationMechanisms
            | ErrorCode::TrialExpired
            | ErrorCode::NotFound
            | ErrorCode::Unknown(_) => Self::Rejected,
        }
    }
}

impl From<RequestError> for ConnectError {
    fn from(error: RequestError) -> Self {
        match error {
            RequestError::Connection | RequestError::Timeout | RequestError::Tls => {
                Self::Unreachable
            }
            RequestError::HttpStatus(_) | RequestError::Protocol | RequestError::Other => {
                Self::NotSubsonic
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use loom_subsonic::parse_response;

    use super::*;

    const NOT_FOUND_STATUS: u16 = 404;
    const HTML_PAGE: &str = "<!doctype html><title>Router login</title>";

    fn server_error(code: ErrorCode) -> SubsonicError {
        SubsonicError::Server {
            code,
            message: None,
        }
    }

    #[test]
    fn classifies_a_wrong_password_as_wrong_credentials() {
        assert_eq!(
            ConnectError::from(server_error(ErrorCode::WrongCredentials)),
            ConnectError::WrongCredentials
        );
    }

    #[test]
    fn classifies_connection_failures_as_unreachable() {
        for request in [
            RequestError::Connection,
            RequestError::Timeout,
            RequestError::Tls,
        ] {
            assert_eq!(
                ConnectError::from(SubsonicError::Request(request)),
                ConnectError::Unreachable
            );
        }
    }

    #[test]
    fn classifies_a_non_subsonic_body_as_not_subsonic() {
        let error = parse_response::<()>(HTML_PAGE).err();

        assert_eq!(
            error.map(ConnectError::from),
            Some(ConnectError::NotSubsonic)
        );
    }

    #[test]
    fn classifies_an_http_error_status_as_not_subsonic() {
        assert_eq!(
            ConnectError::from(SubsonicError::Request(RequestError::HttpStatus(
                NOT_FOUND_STATUS
            ))),
            ConnectError::NotSubsonic
        );
    }

    #[test]
    fn classifies_a_rejected_api_key_as_an_invalid_api_key() {
        assert_eq!(
            ConnectError::from(server_error(ErrorCode::InvalidApiKey)),
            ConnectError::InvalidApiKey
        );
    }

    #[test]
    fn classifies_an_unsupported_authentication_mechanism_as_an_unsupported_sign_in() {
        assert_eq!(
            ConnectError::from(server_error(ErrorCode::AuthenticationMechanismNotSupported)),
            ConnectError::UnsupportedSignIn
        );
    }

    #[test]
    fn classifies_version_mismatches_as_incompatible() {
        for code in [ErrorCode::ClientMustUpgrade, ErrorCode::ServerMustUpgrade] {
            assert_eq!(
                ConnectError::from(server_error(code)),
                ConnectError::Incompatible
            );
        }
    }
}
