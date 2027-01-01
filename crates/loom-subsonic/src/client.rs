mod annotation;
mod bookmarks;
mod browse;
mod discovery;
mod folders;
mod lyrics;
mod media;
mod play_queue;
mod playlists;
mod podcasts;
mod radio;
mod scan;
mod scrobble;
mod search;
mod shares;
mod starred;
mod transcoding;

pub use annotation::StarTarget;
pub use playlists::PlaylistChanges;
pub use transcoding::{TranscodePlan, TranscodeRequest};

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError, RwLock};

use loom_domain::{
    AuthenticatedUrl, Credentials, MusicFolderId, OpenSubsonicExtension, ServerCapabilities,
    ServerUrl,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::auth::{AuthMethod, Authentication};
use crate::error::RequestError;
use crate::extensions::ExtensionsPayload;
use crate::response::parse_response;
use crate::{ErrorCode, SubsonicError};

const API_VERSION: &str = "1.16.1";
const CLIENT_NAME: &str = "loom";
const RESPONSE_FORMAT: &str = "json";
const VERSION_PARAM: &str = "v";
const CLIENT_PARAM: &str = "c";
const FORMAT_PARAM: &str = "f";
const PING_ENDPOINT: &str = "ping";
const EXTENSIONS_ENDPOINT: &str = "getOpenSubsonicExtensions";
const TOKEN_INFO_ENDPOINT: &str = "tokenInfo";
const REST_PATH: &str = "rest";
const PATH_SEPARATOR: &str = "/";
const CONTENT_TYPE_HEADER: &str = "content-type";
const JSON_CONTENT_TYPE: &str = "application/json";
const MAX_BINARY_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Deserialize)]
struct PingPayload {
    #[serde(rename = "openSubsonic", default)]
    open_subsonic: bool,
}

#[derive(Deserialize)]
struct TokenInfoPayload {
    #[serde(rename = "tokenInfo")]
    token_info: TokenInfo,
}

#[derive(Deserialize)]
struct TokenInfo {
    username: String,
}

struct Connection {
    authentication: Authentication,
    capabilities: ServerCapabilities,
}

pub struct SubsonicClient {
    agent: ureq::Agent,
    server: ServerUrl,
    sign_in: Mutex<Authentication>,
    failed_connections: AtomicU64,
    connection: OnceLock<Connection>,
    no_capabilities: ServerCapabilities,
    music_folder: RwLock<Option<MusicFolderId>>,
}

impl SubsonicClient {
    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the server rejects the credentials, when
    /// the request fails, or when the token fallback cannot be performed.
    #[tracing::instrument(skip_all)]
    pub fn connect(server: ServerUrl, credentials: Credentials) -> Result<Self, SubsonicError> {
        let client = Self::unconnected(server, credentials);
        client.reach()?;
        Ok(client)
    }

    #[must_use]
    pub fn unconnected(server: ServerUrl, credentials: Credentials) -> Self {
        Self {
            agent: ureq::Agent::new_with_defaults(),
            server,
            sign_in: Mutex::new(Authentication::from(credentials)),
            failed_connections: AtomicU64::new(0),
            connection: OnceLock::new(),
            no_capabilities: ServerCapabilities::default(),
            music_folder: RwLock::default(),
        }
    }

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the server has not been reached yet and
    /// it rejects the credentials or does not answer.
    pub fn reach(&self) -> Result<(), SubsonicError> {
        self.connection().map(|_| ())
    }

    fn connection(&self) -> Result<&Connection, SubsonicError> {
        if let Some(connection) = self.connection.get() {
            return Ok(connection);
        }
        let failed_before = self.failed_connections.load(Ordering::Acquire);
        let sign_in = self.sign_in.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(connection) = self.connection.get() {
            return Ok(connection);
        }
        if self.failed_connections.load(Ordering::Acquire) != failed_before {
            return Err(RequestError::Connection.into());
        }
        let connection = self.negotiate(&sign_in).inspect_err(|_| {
            self.failed_connections.fetch_add(1, Ordering::Release);
        })?;
        Ok(self.connection.get_or_init(|| connection))
    }

    fn negotiate(&self, sign_in: &Authentication) -> Result<Connection, SubsonicError> {
        let mut connection = Connection {
            authentication: sign_in.clone(),
            capabilities: ServerCapabilities::default(),
        };
        let open_subsonic = match self.ping_over(&connection) {
            Ok(payload) => payload.open_subsonic,
            Err(
                error @ SubsonicError::Server {
                    code: ErrorCode::TokenAuthenticationNotSupported,
                    ..
                },
            ) => {
                connection.authentication =
                    connection.authentication.legacy_fallback().ok_or(error)?;
                self.ping_over(&connection)?.open_subsonic
            }
            Err(error) => return Err(error),
        };
        if open_subsonic {
            connection.capabilities = self.fetch_capabilities(&connection);
        }
        Ok(connection)
    }

    #[must_use]
    pub fn capabilities(&self) -> &ServerCapabilities {
        self.connection()
            .map_or(&self.no_capabilities, |connection| &connection.capabilities)
    }

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the server cannot tell which user an API
    /// key belongs to.
    pub fn username(&self) -> Result<String, SubsonicError> {
        match self.connection()?.authentication.username() {
            Some(username) => Ok(username.to_owned()),
            None => self
                .call::<TokenInfoPayload>(TOKEN_INFO_ENDPOINT, &[])
                .map(|payload| payload.token_info.username),
        }
    }

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the ping request fails or the server
    /// reports an error response.
    pub fn ping(&self) -> Result<(), SubsonicError> {
        self.call::<PingPayload>(PING_ENDPOINT, &[]).map(|_| ())
    }

    fn method(&self) -> Option<AuthMethod> {
        let connection = self.connection.get()?;
        Some(connection.authentication.method())
    }

    fn folder_scope(&self) -> Option<MusicFolderId> {
        self.music_folder
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn ping_over(&self, connection: &Connection) -> Result<PingPayload, SubsonicError> {
        self.call_over(connection, PING_ENDPOINT, &[])
    }

    fn fetch_capabilities(&self, connection: &Connection) -> ServerCapabilities {
        match self.call_over::<ExtensionsPayload>(connection, EXTENSIONS_ENDPOINT, &[]) {
            Ok(payload) => payload.into_capabilities(),
            Err(error) => {
                tracing::warn!(%error, "failed to fetch OpenSubsonic extensions");
                ServerCapabilities::default()
            }
        }
    }

    fn authenticated_url(
        &self,
        endpoint: &str,
        parameters: &[(&str, &str)],
    ) -> Result<AuthenticatedUrl, SubsonicError> {
        self.url_over(self.connection()?, endpoint, parameters)
    }

    fn url_over(
        &self,
        connection: &Connection,
        endpoint: &str,
        parameters: &[(&str, &str)],
    ) -> Result<AuthenticatedUrl, SubsonicError> {
        let base = format!(
            "{server}{PATH_SEPARATOR}{REST_PATH}{PATH_SEPARATOR}{endpoint}",
            server = self.server.as_str()
        );
        let url = parameters.iter().fold(
            AuthenticatedUrl::new(base)
                .with_parameter(VERSION_PARAM, API_VERSION)
                .with_parameter(CLIENT_PARAM, CLIENT_NAME),
            |url, (name, value)| url.with_parameter(*name, *value),
        );

        connection.authentication.authenticate(url)
    }

    #[tracing::instrument(skip_all, fields(endpoint = endpoint, method = ?self.method()))]
    fn call_bytes(
        &self,
        endpoint: &str,
        parameters: &[(&str, &str)],
    ) -> Result<Vec<u8>, SubsonicError> {
        let mut response = self.send(self.connection()?, endpoint, parameters)?;
        let is_json = response
            .headers()
            .get(CONTENT_TYPE_HEADER)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.starts_with(JSON_CONTENT_TYPE));
        let body = response
            .body_mut()
            .with_config()
            .limit(MAX_BINARY_BYTES)
            .read_to_vec()
            .map_err(RequestError::from)?;

        if is_json {
            parse_response::<serde::de::IgnoredAny>(&String::from_utf8_lossy(&body))?;
        }

        Ok(body)
    }

    #[tracing::instrument(skip_all, fields(endpoint = endpoint, method = ?self.method()))]
    fn post_json<T: DeserializeOwned>(
        &self,
        endpoint: &str,
        parameters: &[(&str, &str)],
        body: &impl Serialize,
    ) -> Result<T, SubsonicError> {
        let mut request_parameters = parameters.to_vec();
        request_parameters.push((FORMAT_PARAM, RESPONSE_FORMAT));
        let url = self.authenticated_url(endpoint, &request_parameters)?;

        let mut response = self
            .agent
            .post(&url.expose())
            .send_json(body)
            .map_err(RequestError::from)?;
        let body = response
            .body_mut()
            .read_to_string()
            .map_err(RequestError::from)?;

        parse_response(&body)
    }

    fn call<T: DeserializeOwned>(
        &self,
        endpoint: &str,
        parameters: &[(&str, &str)],
    ) -> Result<T, SubsonicError> {
        self.call_over(self.connection()?, endpoint, parameters)
    }

    #[tracing::instrument(skip_all, fields(endpoint = endpoint, method = ?connection.authentication.method()))]
    fn call_over<T: DeserializeOwned>(
        &self,
        connection: &Connection,
        endpoint: &str,
        parameters: &[(&str, &str)],
    ) -> Result<T, SubsonicError> {
        let body = self
            .send(connection, endpoint, parameters)?
            .body_mut()
            .read_to_string()
            .map_err(RequestError::from)?;

        parse_response(&body)
    }

    fn send(
        &self,
        connection: &Connection,
        endpoint: &str,
        parameters: &[(&str, &str)],
    ) -> Result<ureq::http::Response<ureq::Body>, SubsonicError> {
        let mut request_parameters = parameters.to_vec();
        request_parameters.push((FORMAT_PARAM, RESPONSE_FORMAT));
        let url = self.url_over(connection, endpoint, &request_parameters)?;

        let response = if connection
            .capabilities
            .supports(OpenSubsonicExtension::FormPost)
        {
            self.agent
                .post(url.base())
                .send_form(url.expose_parameters())
        } else {
            self.agent.get(&url.expose()).call()
        };

        Ok(response.map_err(RequestError::from)?)
    }
}
