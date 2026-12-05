use loom_domain::Credentials;
use serde::de::{DeserializeOwned, IgnoredAny};

use crate::auth::AuthMethod;
use crate::error::RequestError;
use crate::response::parse_response;
use crate::server_url::ServerUrl;
use crate::{ErrorCode, SubsonicError};

const API_VERSION: &str = "1.16.1";
const CLIENT_NAME: &str = "loom";
const RESPONSE_FORMAT: &str = "json";
const VERSION_PARAM: &str = "v";
const CLIENT_PARAM: &str = "c";
const FORMAT_PARAM: &str = "f";
const PING_ENDPOINT: &str = "ping";
const REST_PATH: &str = "rest";
const PATH_SEPARATOR: &str = "/";

pub struct SubsonicClient {
    agent: ureq::Agent,
    server: ServerUrl,
    credentials: Credentials,
    auth_method: AuthMethod,
}

impl SubsonicClient {
    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the server rejects the credentials, when
    /// the request fails, or when the token fallback cannot be performed.
    #[tracing::instrument(skip_all)]
    pub fn connect(server: ServerUrl, credentials: Credentials) -> Result<Self, SubsonicError> {
        let mut client = Self {
            agent: ureq::Agent::new_with_defaults(),
            server,
            credentials,
            auth_method: AuthMethod::Token,
        };

        match client.ping() {
            Ok(()) => return Ok(client),
            Err(SubsonicError::Server {
                code: ErrorCode::TokenAuthenticationNotSupported,
                ..
            }) => {}
            Err(error) => return Err(error),
        }

        client.auth_method = AuthMethod::LegacyPassword;
        client.ping()?;

        Ok(client)
    }

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the ping request fails or the server
    /// reports an error response.
    pub fn ping(&self) -> Result<(), SubsonicError> {
        let _: IgnoredAny = self.get(PING_ENDPOINT)?;
        Ok(())
    }

    #[tracing::instrument(skip_all, fields(endpoint = endpoint, method = ?self.auth_method))]
    fn get<T: DeserializeOwned>(&self, endpoint: &str) -> Result<T, SubsonicError> {
        let url = format!(
            "{server}{PATH_SEPARATOR}{REST_PATH}{PATH_SEPARATOR}{endpoint}",
            server = self.server.as_str()
        );
        let mut request = self
            .agent
            .get(&url)
            .query(VERSION_PARAM, API_VERSION)
            .query(CLIENT_PARAM, CLIENT_NAME)
            .query(FORMAT_PARAM, RESPONSE_FORMAT);

        for (name, value) in self.auth_method.query_parameters(&self.credentials)? {
            request = request.query(name, value);
        }

        let mut response = request.call().map_err(RequestError::from)?;
        let body = response
            .body_mut()
            .read_to_string()
            .map_err(RequestError::from)?;

        parse_response(&body)
    }
}
