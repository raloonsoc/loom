use std::fmt::Write;

use loom_domain::{Credentials, ServerUrl};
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

const CREDENTIAL_PARAMS: [&str; 5] = ["u", "t", "s", "p", "apiKey"];

pub(crate) fn query_param<'a>(path_and_query: &'a str, key: &str) -> Option<&'a str> {
    let (_, query) = path_and_query.split_once('?')?;

    form_param(query, key)
}

pub(crate) fn form_param<'a>(form: &'a str, key: &str) -> Option<&'a str> {
    form.split('&')
        .filter_map(|pair| pair.split_once('='))
        .find_map(|(name, value)| (name == key).then_some(value))
}

pub(crate) fn token_is_valid(path_and_query: &str) -> bool {
    path_and_query
        .split_once('?')
        .is_some_and(|(_, query)| form_token_is_valid(query))
}

pub(crate) fn form_token_is_valid(form: &str) -> bool {
    let Some(salt) = form_param(form, "s") else {
        return false;
    };
    let Some(token) = form_param(form, "t") else {
        return false;
    };

    !salt.is_empty() && token == expected_token(salt)
}

pub(crate) fn url_has_no_credentials(path_and_query: &str) -> bool {
    CREDENTIAL_PARAMS
        .iter()
        .all(|name| query_param(path_and_query, name).is_none())
}

pub(crate) fn body_token_is_valid(request: &mockito::Request) -> bool {
    request
        .utf8_lossy_body()
        .is_ok_and(|body| form_token_is_valid(&body))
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
) -> Result<ServerUrl, loom_domain::ServerUrlError> {
    ServerUrl::try_from(server.url().as_str())
}
