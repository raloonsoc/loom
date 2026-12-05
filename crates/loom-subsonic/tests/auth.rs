use std::fmt::Write;
use std::sync::{Arc, Mutex, PoisonError};

use loom_domain::Credentials;
use loom_subsonic::{ErrorCode, RequestError, ServerUrl, SubsonicClient, SubsonicError};
use md5::{Digest, Md5};
use mockito::Matcher;

const PING_PATH: &str = "/rest/ping";
const USERNAME: &str = "alice";
const PASSWORD: &str = "correct horse battery staple";
const API_VERSION: &str = "1.16.1";
const CLIENT_NAME: &str = "loom";
const FORMAT: &str = "json";
const TOKEN_AUTHENTICATION_NOT_SUPPORTED: &str =
    include_str!("fixtures/airsonic_token_authentication_not_supported.json");
const WRONG_CREDENTIALS: &str = include_str!("fixtures/navidrome_wrong_credentials.json");
const PING_OK: &str = include_str!("fixtures/gonic_ping_ok.json");

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut encoded, byte| {
        let _ = write!(encoded, "{byte:02x}");
        encoded
    })
}

fn md5_hex(input: &[u8]) -> String {
    hex_encode(&Md5::digest(input))
}

fn expected_token(salt: &str) -> String {
    md5_hex(format!("{PASSWORD}{salt}").as_bytes())
}

fn query_param<'a>(path_and_query: &'a str, key: &str) -> Option<&'a str> {
    let (_, query) = path_and_query.split_once('?')?;

    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find_map(|(name, value)| (name == key).then_some(value))
}

fn token_is_valid(path_and_query: &str) -> bool {
    let Some(salt) = query_param(path_and_query, "s") else {
        return false;
    };
    let Some(token) = query_param(path_and_query, "t") else {
        return false;
    };

    !salt.is_empty() && token == expected_token(salt)
}

fn common_query_matchers() -> Matcher {
    Matcher::AllOf(vec![
        Matcher::UrlEncoded("u".into(), USERNAME.into()),
        Matcher::UrlEncoded("v".into(), API_VERSION.into()),
        Matcher::UrlEncoded("c".into(), CLIENT_NAME.into()),
        Matcher::UrlEncoded("f".into(), FORMAT.into()),
    ])
}

fn credentials() -> Credentials {
    Credentials::new(USERNAME, PASSWORD)
}

fn server_url(server: &mockito::ServerGuard) -> Result<ServerUrl, loom_subsonic::ServerUrlError> {
    ServerUrl::try_from(server.url().as_str())
}

#[test]
fn connect_with_token_authentication_pings_successfully() -> Result<(), Box<dyn std::error::Error>>
{
    let mut server = mockito::Server::new();
    let ping = server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_body(PING_OK)
        .expect(1)
        .create();

    SubsonicClient::connect(server_url(&server)?, credentials())?;

    ping.assert();

    Ok(())
}

#[test]
fn retries_with_legacy_password_when_token_authentication_is_not_supported()
-> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let encoded_password = format!("enc:{}", hex_encode(PASSWORD.as_bytes()));

    let token_ping = server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_body(TOKEN_AUTHENTICATION_NOT_SUPPORTED)
        .expect(1)
        .create();
    let legacy_ping = server
        .mock("GET", PING_PATH)
        .match_query(Matcher::AllOf(vec![
            Matcher::UrlEncoded("u".into(), USERNAME.into()),
            Matcher::UrlEncoded("p".into(), encoded_password),
            Matcher::UrlEncoded("v".into(), API_VERSION.into()),
            Matcher::UrlEncoded("c".into(), CLIENT_NAME.into()),
            Matcher::UrlEncoded("f".into(), FORMAT.into()),
        ]))
        .match_request(|request| query_param(request.path_and_query(), "t").is_none())
        .with_body(PING_OK)
        .expect(1)
        .create();

    SubsonicClient::connect(server_url(&server)?, credentials())?;

    token_ping.assert();
    legacy_ping.assert();

    Ok(())
}

#[test]
fn does_not_retry_with_legacy_password_on_wrong_credentials()
-> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let ping = server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_body(WRONG_CREDENTIALS)
        .expect(1)
        .create();

    let result = SubsonicClient::connect(server_url(&server)?, credentials());

    assert!(matches!(
        result,
        Err(SubsonicError::Server {
            code: ErrorCode::WrongCredentials,
            ..
        })
    ));
    ping.assert();

    Ok(())
}

#[test]
fn uses_a_fresh_salt_for_every_request() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let recorded_salts = Arc::new(Mutex::new(Vec::new()));
    let salts = Arc::clone(&recorded_salts);

    let ping = server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .match_request(move |request| {
            let path_and_query = request.path_and_query();
            let Some(salt) = query_param(path_and_query, "s") else {
                return false;
            };

            salts
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(salt.to_owned());
            token_is_valid(path_and_query)
        })
        .with_body(PING_OK)
        .expect(2)
        .create();

    let client = SubsonicClient::connect(server_url(&server)?, credentials())?;
    client.ping()?;

    ping.assert();

    let salts = recorded_salts
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    assert_eq!(salts.len(), 2);
    assert_ne!(salts[0], salts[1]);

    Ok(())
}

#[test]
fn maps_http_failures_without_leaking_credentials() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let ping = server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_status(500)
        .expect(1)
        .create();

    let result = SubsonicClient::connect(server_url(&server)?, credentials());
    let Err(error) = result else {
        return Err("expected the connection to fail".into());
    };

    assert!(
        matches!(error, SubsonicError::Request(RequestError::HttpStatus(500))),
        "unexpected error: {error:?}"
    );
    let displayed = error.to_string();
    assert!(!displayed.contains(PASSWORD));
    assert!(!displayed.contains(&hex_encode(PASSWORD.as_bytes())));
    assert!(!displayed.contains("enc:"));
    ping.assert();

    Ok(())
}
