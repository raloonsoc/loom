use thiserror::Error;

const NOT_OFFERED_STATUSES: [u16; 4] = [404, 405, 410, 501];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCode {
    Generic,
    MissingParameter,
    ClientMustUpgrade,
    ServerMustUpgrade,
    WrongCredentials,
    TokenAuthenticationNotSupported,
    AuthenticationMechanismNotSupported,
    ConflictingAuthenticationMechanisms,
    InvalidApiKey,
    NotAuthorized,
    TrialExpired,
    NotFound,
    Unknown(u32),
}

impl From<u32> for ErrorCode {
    fn from(code: u32) -> Self {
        match code {
            0 => Self::Generic,
            10 => Self::MissingParameter,
            20 => Self::ClientMustUpgrade,
            30 => Self::ServerMustUpgrade,
            40 => Self::WrongCredentials,
            41 => Self::TokenAuthenticationNotSupported,
            42 => Self::AuthenticationMechanismNotSupported,
            43 => Self::ConflictingAuthenticationMechanisms,
            44 => Self::InvalidApiKey,
            50 => Self::NotAuthorized,
            60 => Self::TrialExpired,
            70 => Self::NotFound,
            unknown => Self::Unknown(unknown),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum RequestError {
    #[error("HTTP status {0}")]
    HttpStatus(u16),
    #[error("connection failed")]
    Connection,
    #[error("request timed out")]
    Timeout,
    #[error("TLS failure")]
    Tls,
    #[error("protocol failure")]
    Protocol,
    #[error("request failed")]
    Other,
}

impl From<ureq::Error> for RequestError {
    fn from(error: ureq::Error) -> Self {
        match error {
            ureq::Error::StatusCode(status) => Self::HttpStatus(status),
            ureq::Error::Timeout(_) => Self::Timeout,
            ureq::Error::HostNotFound
            | ureq::Error::ConnectionFailed
            | ureq::Error::Io(_)
            | ureq::Error::ConnectProxyFailed(_) => Self::Connection,
            ureq::Error::Tls(_) | ureq::Error::Rustls(_) | ureq::Error::Pem(_) => Self::Tls,
            ureq::Error::Protocol(_) => Self::Protocol,
            _ => Self::Other,
        }
    }
}

#[derive(Debug, Error)]
pub enum SubsonicError {
    #[error("subsonic server failed with {code:?}")]
    Server {
        code: ErrorCode,
        message: Option<String>,
    },
    #[error("malformed subsonic response")]
    MalformedResponse(#[from] serde_json::Error),
    #[error("request failed")]
    Request(#[from] RequestError),
    #[error("failed to generate authentication salt")]
    Salt(#[from] getrandom::Error),
    #[error("subsonic response contains an invalid identifier")]
    InvalidId(#[from] loom_domain::IdError),
    #[error("subsonic response contains an invalid play queue")]
    InvalidQueue(#[from] loom_domain::QueueError),
}

impl SubsonicError {
    #[must_use]
    pub fn says_not_offered(&self) -> bool {
        match self {
            Self::Server { .. } => true,
            Self::Request(RequestError::HttpStatus(status)) => {
                NOT_OFFERED_STATUSES.contains(status)
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_answer_says_that_something_is_not_offered() {
        let refused = SubsonicError::Server {
            code: ErrorCode::Generic,
            message: None,
        };
        assert!(refused.says_not_offered());
        for (error, not_offered) in [
            (RequestError::HttpStatus(501), true),
            (RequestError::HttpStatus(410), true),
            (RequestError::HttpStatus(502), false),
            (RequestError::Connection, false),
            (RequestError::Timeout, false),
        ] {
            assert_eq!(
                SubsonicError::Request(error).says_not_offered(),
                not_offered,
                "{error}"
            );
        }
    }

    #[test]
    fn maps_every_documented_code_to_its_variant() {
        let documented = [
            (0, ErrorCode::Generic),
            (10, ErrorCode::MissingParameter),
            (20, ErrorCode::ClientMustUpgrade),
            (30, ErrorCode::ServerMustUpgrade),
            (40, ErrorCode::WrongCredentials),
            (41, ErrorCode::TokenAuthenticationNotSupported),
            (42, ErrorCode::AuthenticationMechanismNotSupported),
            (43, ErrorCode::ConflictingAuthenticationMechanisms),
            (44, ErrorCode::InvalidApiKey),
            (50, ErrorCode::NotAuthorized),
            (60, ErrorCode::TrialExpired),
            (70, ErrorCode::NotFound),
        ];

        for (wire_code, expected) in documented {
            assert_eq!(ErrorCode::from(wire_code), expected);
        }
    }

    #[test]
    fn keeps_unmapped_codes_as_unknown() {
        assert_eq!(ErrorCode::from(99), ErrorCode::Unknown(99));
    }
}
