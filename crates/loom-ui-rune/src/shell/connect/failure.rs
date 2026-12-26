use thiserror::Error;

use crate::ConnectError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ConnectFailure {
    #[error("Enter an address that starts with http:// or https://.")]
    InvalidUrl,
    #[error(transparent)]
    Connection(#[from] ConnectError),
}

impl ConnectFailure {
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::InvalidUrl => "Check the server address",
            Self::Connection(ConnectError::WrongCredentials) => "Wrong username or password",
            Self::Connection(ConnectError::InvalidApiKey) => "Invalid API key",
            Self::Connection(ConnectError::UnsupportedSignIn) => "Sign-in method not supported",
            Self::Connection(ConnectError::Unreachable) => "Can't reach the server",
            Self::Connection(ConnectError::NotSubsonic) => "Not a Subsonic server",
            Self::Connection(ConnectError::Incompatible) => "Incompatible server",
            Self::Connection(ConnectError::Rejected) => "The server refused to connect",
            Self::Connection(ConnectError::NotSaved) => "Couldn't save the server",
            Self::Connection(ConnectError::PasswordMissing) => "Saved sign-in not found",
        }
    }
}
