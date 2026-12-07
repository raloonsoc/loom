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

use std::sync::{PoisonError, RwLock};

use loom_domain::{
    AuthenticatedUrl, Credentials, MusicFolderId, OpenSubsonicExtension, ServerCapabilities,
    ServerUrl,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::auth::Authentication;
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

pub struct SubsonicClient {
    agent: ureq::Agent,
    server: ServerUrl,
    authentication: Authentication,
    capabilities: ServerCapabilities,
    music_folder: RwLock<Option<MusicFolderId>>,
}

impl SubsonicClient {
    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the server rejects the credentials, when
    /// the request fails, or when the token fallback cannot be performed.
    #[tracing::instrument(skip_all)]
    pub fn connect(server: ServerUrl, credentials: Credentials) -> Result<Self, SubsonicError> {
        let mut client = Self::new(server, credentials);

        let open_subsonic = match client.ping_payload() {
            Ok(payload) => payload.open_subsonic,
            Err(
                error @ SubsonicError::Server {
                    code: ErrorCode::TokenAuthenticationNotSupported,
                    ..
                },
            ) => {
                client.authentication = client.authentication.legacy_fallback().ok_or(error)?;
                client.ping_payload()?.open_subsonic
            }
            Err(error) => return Err(error),
        };

        if open_subsonic {
            client.capabilities = client.fetch_capabilities();
        }

        Ok(client)
    }

    #[must_use]
    pub fn capabilities(&self) -> &ServerCapabilities {
        &self.capabilities
    }

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the server cannot tell which user an API
    /// key belongs to.
    pub fn username(&self) -> Result<String, SubsonicError> {
        match self.authentication.username() {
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
        self.ping_payload().map(|_| ())
    }

    fn new(server: ServerUrl, credentials: Credentials) -> Self {
        Self {
            agent: ureq::Agent::new_with_defaults(),
            server,
            authentication: Authentication::from(credentials),
            capabilities: ServerCapabilities::default(),
            music_folder: RwLock::default(),
        }
    }

    fn folder_scope(&self) -> Option<MusicFolderId> {
        self.music_folder
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn ping_payload(&self) -> Result<PingPayload, SubsonicError> {
        self.call(PING_ENDPOINT, &[])
    }

    fn fetch_capabilities(&self) -> ServerCapabilities {
        match self.call::<ExtensionsPayload>(EXTENSIONS_ENDPOINT, &[]) {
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

        self.authentication.authenticate(url)
    }

    #[tracing::instrument(skip_all, fields(endpoint = endpoint, method = ?self.authentication.method()))]
    fn call_bytes(
        &self,
        endpoint: &str,
        parameters: &[(&str, &str)],
    ) -> Result<Vec<u8>, SubsonicError> {
        let mut response = self.send(endpoint, parameters)?;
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

    #[tracing::instrument(skip_all, fields(endpoint = endpoint, method = ?self.authentication.method()))]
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

    #[tracing::instrument(skip_all, fields(endpoint = endpoint, method = ?self.authentication.method()))]
    fn call<T: DeserializeOwned>(
        &self,
        endpoint: &str,
        parameters: &[(&str, &str)],
    ) -> Result<T, SubsonicError> {
        let body = self
            .send(endpoint, parameters)?
            .body_mut()
            .read_to_string()
            .map_err(RequestError::from)?;

        parse_response(&body)
    }

    fn send(
        &self,
        endpoint: &str,
        parameters: &[(&str, &str)],
    ) -> Result<ureq::http::Response<ureq::Body>, SubsonicError> {
        let mut request_parameters = parameters.to_vec();
        request_parameters.push((FORMAT_PARAM, RESPONSE_FORMAT));
        let url = self.authenticated_url(endpoint, &request_parameters)?;

        let response = if self.capabilities.supports(OpenSubsonicExtension::FormPost) {
            self.agent
                .post(url.base())
                .send_form(url.expose_parameters())
        } else {
            self.agent.get(&url.expose()).call()
        };

        Ok(response.map_err(RequestError::from)?)
    }
}
