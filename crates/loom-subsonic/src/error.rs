use thiserror::Error;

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

#[derive(Debug, Error)]
pub enum SubsonicError {
    #[error("subsonic server failed with {code:?}")]
    Server {
        code: ErrorCode,
        message: Option<String>,
    },
    #[error("malformed subsonic response")]
    MalformedResponse(#[from] serde_json::Error),
}

#[cfg(test)]
mod tests {
    use super::*;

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
