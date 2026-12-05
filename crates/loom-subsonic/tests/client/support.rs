use std::fmt::Write;

use loom_domain::Credentials;
use loom_subsonic::ServerUrl;
use md5::{Digest, Md5};
use mockito::Matcher;

pub(crate) const PING_PATH: &str = "/rest/ping";
pub(crate) const USERNAME: &str = "alice";
pub(crate) const PASSWORD: &str = "correct horse battery staple";
pub(crate) const API_VERSION: &str = "1.16.1";
pub(crate) const CLIENT_NAME: &str = "loom";
pub(crate) const FORMAT: &str = "json";

pub(crate) fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut encoded, byte| {
        let _ = write!(encoded, "{byte:02x}");
        encoded
    })
}

pub(crate) fn md5_hex(input: &[u8]) -> String {
    hex_encode(&Md5::digest(input))
}

pub(crate) fn expected_token(salt: &str) -> String {
    md5_hex(format!("{PASSWORD}{salt}").as_bytes())
}

pub(crate) fn query_param<'a>(path_and_query: &'a str, key: &str) -> Option<&'a str> {
    let (_, query) = path_and_query.split_once('?')?;

    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find_map(|(name, value)| (name == key).then_some(value))
}

pub(crate) fn token_is_valid(path_and_query: &str) -> bool {
    let Some(salt) = query_param(path_and_query, "s") else {
        return false;
    };
    let Some(token) = query_param(path_and_query, "t") else {
        return false;
    };

    !salt.is_empty() && token == expected_token(salt)
}

pub(crate) fn common_query_matchers() -> Matcher {
    Matcher::AllOf(vec![
        Matcher::UrlEncoded("u".into(), USERNAME.into()),
        Matcher::UrlEncoded("v".into(), API_VERSION.into()),
        Matcher::UrlEncoded("c".into(), CLIENT_NAME.into()),
        Matcher::UrlEncoded("f".into(), FORMAT.into()),
    ])
}

pub(crate) fn credentials() -> Credentials {
    Credentials::new(USERNAME, PASSWORD)
}

pub(crate) fn server_url(
    server: &mockito::ServerGuard,
) -> Result<ServerUrl, loom_subsonic::ServerUrlError> {
    ServerUrl::try_from(server.url().as_str())
}
