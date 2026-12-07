use loom_domain::Credentials;
use loom_subsonic::{ErrorCode, SubsonicClient, SubsonicError};
use mockito::{Matcher, Mock, ServerGuard};

use crate::support::{
    API_VERSION, CLIENT_NAME, FORMAT, PING_PATH, USERNAME, server_url, url_has_no_credentials,
};

const API_KEY: &str = "nd-9f8e7d6c5b4a3210";
const EXTENSIONS_PATH: &str = "/rest/getOpenSubsonicExtensions";
const TOKEN_INFO_PATH: &str = "/rest/tokenInfo";
const ARTISTS_PATH: &str = "/rest/getArtists";
const NAVIDROME_PING_OK: &str = include_str!("../fixtures/navidrome_ping_ok.json");
const NAVIDROME_EXTENSIONS: &str =
    include_str!("../fixtures/navidrome_open_subsonic_extensions.json");
const NAVIDROME_TOKEN_INFO: &str = include_str!("../fixtures/navidrome_token_info.json");
const NAVIDROME_ARTISTS: &str = include_str!("../fixtures/navidrome_get_artists.json");
const INVALID_API_KEY: &str = include_str!("../fixtures/navidrome_invalid_api_key.json");
const MECHANISM_NOT_SUPPORTED: &str =
    include_str!("../fixtures/airsonic_authentication_mechanism_not_supported.json");
const PASSWORD_PARAMS: [&str; 4] = ["u", "t", "s", "p"];

fn api_key_query() -> Matcher {
    Matcher::AllOf(vec![
        Matcher::UrlEncoded("apiKey".into(), API_KEY.into()),
        Matcher::UrlEncoded("v".into(), API_VERSION.into()),
        Matcher::UrlEncoded("c".into(), CLIENT_NAME.into()),
        Matcher::UrlEncoded("f".into(), FORMAT.into()),
    ])
}

fn has_no_password_params(form: &str) -> bool {
    form.split('&')
        .filter_map(|pair| pair.split_once('='))
        .all(|(name, _)| !PASSWORD_PARAMS.contains(&name))
}

fn query_has_no_password_params(request: &mockito::Request) -> bool {
    request
        .path_and_query()
        .split_once('?')
        .is_none_or(|(_, query)| has_no_password_params(query))
}

fn expect_api_key_get(server: &mut ServerGuard, path: &str, body: &str) -> Mock {
    server
        .mock("GET", path)
        .match_query(api_key_query())
        .match_request(query_has_no_password_params)
        .with_body(body)
        .expect(1)
        .create()
}

#[test]
fn authenticates_every_request_with_the_api_key_and_never_sends_a_username()
-> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let ping = expect_api_key_get(&mut server, PING_PATH, NAVIDROME_PING_OK);
    let extensions = expect_api_key_get(&mut server, EXTENSIONS_PATH, NAVIDROME_EXTENSIONS);
    let artists = server
        .mock("POST", ARTISTS_PATH)
        .match_body(api_key_query())
        .match_request(|request| {
            url_has_no_credentials(request.path_and_query())
                && request
                    .utf8_lossy_body()
                    .is_ok_and(|body| has_no_password_params(&body))
        })
        .with_body(NAVIDROME_ARTISTS)
        .expect(1)
        .create();

    let client = SubsonicClient::connect(server_url(&server)?, Credentials::api_key(API_KEY))?;
    client.artists()?;

    ping.assert();
    extensions.assert();
    artists.assert();

    Ok(())
}

#[test]
fn media_urls_carry_the_api_key_without_a_username() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    expect_api_key_get(&mut server, PING_PATH, NAVIDROME_PING_OK);
    expect_api_key_get(&mut server, EXTENSIONS_PATH, NAVIDROME_EXTENSIONS);

    let client = SubsonicClient::connect(server_url(&server)?, Credentials::api_key(API_KEY))?;
    let url = client
        .stream_url(
            &loom_domain::TrackId::try_from("tr-1")?,
            loom_domain::StreamQuality::Original,
        )?
        .expose();

    assert!(url.contains(&format!("apiKey={API_KEY}")));
    let (_, query) = url.split_once('?').ok_or("stream URL has no query")?;
    assert!(has_no_password_params(query));

    Ok(())
}

#[test]
fn resolves_the_username_of_an_api_key_through_token_info() -> Result<(), Box<dyn std::error::Error>>
{
    let mut server = mockito::Server::new();
    expect_api_key_get(&mut server, PING_PATH, NAVIDROME_PING_OK);
    expect_api_key_get(&mut server, EXTENSIONS_PATH, NAVIDROME_EXTENSIONS);
    let token_info = server
        .mock("POST", TOKEN_INFO_PATH)
        .match_body(api_key_query())
        .with_body(NAVIDROME_TOKEN_INFO)
        .expect(1)
        .create();

    let client = SubsonicClient::connect(server_url(&server)?, Credentials::api_key(API_KEY))?;

    assert_eq!(client.username()?, USERNAME);
    token_info.assert();

    Ok(())
}

#[test]
fn reports_an_invalid_api_key() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    expect_api_key_get(&mut server, PING_PATH, INVALID_API_KEY);

    let result = SubsonicClient::connect(server_url(&server)?, Credentials::api_key(API_KEY));

    assert!(matches!(
        result,
        Err(SubsonicError::Server {
            code: ErrorCode::InvalidApiKey,
            ..
        })
    ));

    Ok(())
}

#[test]
fn does_not_fall_back_to_a_password_when_the_server_rejects_api_keys()
-> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let ping = server
        .mock("GET", PING_PATH)
        .match_query(Matcher::Any)
        .with_body(MECHANISM_NOT_SUPPORTED)
        .expect(1)
        .create();

    let result = SubsonicClient::connect(server_url(&server)?, Credentials::api_key(API_KEY));

    assert!(matches!(
        result,
        Err(SubsonicError::Server {
            code: ErrorCode::AuthenticationMechanismNotSupported,
            ..
        })
    ));
    ping.assert();

    Ok(())
}
