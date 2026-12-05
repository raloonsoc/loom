use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::{ErrorCode, SubsonicError};

#[derive(Deserialize)]
struct Envelope {
    #[serde(rename = "subsonic-response")]
    response: Response,
}

#[derive(Deserialize)]
struct Response {
    status: Status,
    error: Option<ErrorPayload>,
    #[serde(flatten)]
    payload: serde_json::Map<String, serde_json::Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Status {
    Ok,
    Failed,
}

#[derive(Deserialize)]
struct ErrorPayload {
    code: u32,
    message: Option<String>,
}

impl From<ErrorPayload> for SubsonicError {
    fn from(error: ErrorPayload) -> Self {
        Self::Server {
            code: error.code.into(),
            message: error.message,
        }
    }
}

/// # Errors
///
/// Returns [`SubsonicError::Server`] when the server reports a failed response,
/// and [`SubsonicError::MalformedResponse`] when the body is not a valid envelope.
pub fn parse_response<T: DeserializeOwned>(body: &str) -> Result<T, SubsonicError> {
    let Envelope { response } = serde_json::from_str(body)?;
    let Response {
        status,
        error,
        payload,
    } = response;

    match status {
        Status::Ok => Ok(serde_json::from_value(payload.into())?),
        Status::Failed => Err(match error {
            Some(error) => error.into(),
            None => SubsonicError::Server {
                code: ErrorCode::Generic,
                message: None,
            },
        }),
    }
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    use super::*;

    #[derive(Debug, Deserialize, PartialEq, Eq)]
    struct Ping {
        version: String,
        #[serde(rename = "type")]
        server_type: String,
    }

    const NAVIDROME_WRONG_CREDENTIALS: &str =
        include_str!("../tests/fixtures/navidrome_wrong_credentials.json");
    const GONIC_PING_OK: &str = include_str!("../tests/fixtures/gonic_ping_ok.json");
    const TOKEN_AUTHENTICATION_NOT_SUPPORTED: &str =
        include_str!("../tests/fixtures/airsonic_token_authentication_not_supported.json");
    const UNKNOWN_ERROR_CODE: &str =
        include_str!("../tests/fixtures/navidrome_unknown_error_code.json");
    const FAILED_WITHOUT_ERROR: &str =
        include_str!("../tests/fixtures/gonic_failed_without_error.json");

    #[test]
    fn returns_wrong_credentials_for_navidrome_code_40() {
        assert!(matches!(
            parse_response::<Ping>(NAVIDROME_WRONG_CREDENTIALS),
            Err(SubsonicError::Server {
                code: ErrorCode::WrongCredentials,
                ..
            })
        ));
    }

    #[test]
    fn returns_token_authentication_not_supported_for_code_41() {
        assert!(matches!(
            parse_response::<Ping>(TOKEN_AUTHENTICATION_NOT_SUPPORTED),
            Err(SubsonicError::Server {
                code: ErrorCode::TokenAuthenticationNotSupported,
                ..
            })
        ));
    }

    #[test]
    fn returns_unknown_code_for_unmapped_server_error() {
        assert!(matches!(
            parse_response::<Ping>(UNKNOWN_ERROR_CODE),
            Err(SubsonicError::Server {
                code: ErrorCode::Unknown(99),
                ..
            })
        ));
    }

    #[test]
    fn returns_generic_code_when_failed_status_has_no_error() {
        assert!(matches!(
            parse_response::<Ping>(FAILED_WITHOUT_ERROR),
            Err(SubsonicError::Server {
                code: ErrorCode::Generic,
                message: None,
            })
        ));
    }

    #[test]
    fn parses_payload_from_gonic_ok_response() {
        assert_eq!(
            parse_response::<Ping>(GONIC_PING_OK).ok(),
            Some(Ping {
                version: "1.16.1".to_owned(),
                server_type: "gonic".to_owned(),
            })
        );
    }

    #[test]
    fn returns_malformed_response_for_invalid_json() {
        assert!(matches!(
            parse_response::<Ping>("not json"),
            Err(SubsonicError::MalformedResponse(_))
        ));
    }

    #[test]
    fn returns_malformed_response_when_envelope_is_missing() {
        assert!(matches!(
            parse_response::<Ping>("{}"),
            Err(SubsonicError::MalformedResponse(_))
        ));
    }
}
