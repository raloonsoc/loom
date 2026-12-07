use std::num::NonZeroU32;

use loom_domain::CoverArtId;
use loom_subsonic::SubsonicClient;
use mockito::{Matcher, ServerGuard};

use crate::support::{
    API_VERSION, CLIENT_NAME, FORMAT, PING_PATH, USERNAME, body_token_is_valid,
    common_query_matchers, credentials, server_url, token_is_valid, url_has_no_credentials,
};

const EXTENSIONS_PATH: &str = "/rest/getOpenSubsonicExtensions";
const ARTISTS_PATH: &str = "/rest/getArtists";
const COVER_ART_PATH: &str = "/rest/getCoverArt";
const FORM_CONTENT_TYPE: &str = "application/x-www-form-urlencoded";
const CLASSIC_PING_OK: &str = include_str!("../fixtures/subsonic_classic_ping_ok.json");
const NAVIDROME_PING_OK: &str = include_str!("../fixtures/navidrome_ping_ok.json");
const NAVIDROME_EXTENSIONS: &str =
    include_str!("../fixtures/navidrome_open_subsonic_extensions.json");
const NAVIDROME_ARTISTS: &str = include_str!("../fixtures/navidrome_get_artists.json");
const COVER_ID: &str = "al-42";
const COVER_SIZE: u32 = 300;
const COVER_BYTES: &[u8] = b"\x89PNG cover";

fn connect_with_form_post(
    server: &mut ServerGuard,
) -> Result<SubsonicClient, Box<dyn std::error::Error>> {
    server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_body(NAVIDROME_PING_OK)
        .create();
    server
        .mock("GET", EXTENSIONS_PATH)
        .match_query(common_query_matchers())
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_body(NAVIDROME_EXTENSIONS)
        .create();

    Ok(SubsonicClient::connect(server_url(server)?, credentials())?)
}

fn form_body_matchers(extra: Vec<Matcher>) -> Matcher {
    Matcher::AllOf(
        [
            vec![
                Matcher::UrlEncoded("u".into(), USERNAME.into()),
                Matcher::UrlEncoded("v".into(), API_VERSION.into()),
                Matcher::UrlEncoded("c".into(), CLIENT_NAME.into()),
                Matcher::UrlEncoded("f".into(), FORMAT.into()),
            ],
            extra,
        ]
        .concat(),
    )
}

#[test]
fn browsing_requests_carry_credentials_in_the_form_body_when_the_server_supports_form_post()
-> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connect_with_form_post(&mut server)?;
    let query_request = server.mock("GET", ARTISTS_PATH).expect(0).create();
    let form_request = server
        .mock("POST", ARTISTS_PATH)
        .match_header("content-type", FORM_CONTENT_TYPE)
        .match_body(form_body_matchers(Vec::new()))
        .match_request(|request| {
            url_has_no_credentials(request.path_and_query()) && body_token_is_valid(request)
        })
        .with_body(NAVIDROME_ARTISTS)
        .expect(1)
        .create();

    let artists = client.artists()?;

    assert_ne!(artists, Vec::new());
    query_request.assert();
    form_request.assert();

    Ok(())
}

#[test]
fn binary_requests_carry_credentials_in_the_form_body_when_the_server_supports_form_post()
-> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connect_with_form_post(&mut server)?;
    let form_request = server
        .mock("POST", COVER_ART_PATH)
        .match_body(form_body_matchers(vec![
            Matcher::UrlEncoded("id".into(), COVER_ID.into()),
            Matcher::UrlEncoded("size".into(), COVER_SIZE.to_string()),
        ]))
        .match_request(|request| {
            url_has_no_credentials(request.path_and_query()) && body_token_is_valid(request)
        })
        .with_header("content-type", "image/png")
        .with_body(COVER_BYTES)
        .expect(1)
        .create();

    let bytes = client.cover_art(
        &CoverArtId::try_from(COVER_ID)?,
        NonZeroU32::new(COVER_SIZE),
    )?;

    assert_eq!(bytes, COVER_BYTES);
    form_request.assert();

    Ok(())
}

#[test]
fn media_urls_keep_query_authentication_when_the_server_supports_form_post()
-> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connect_with_form_post(&mut server)?;

    let url = client.cover_art_url(&CoverArtId::try_from(COVER_ID)?, None)?;

    assert!(token_is_valid(&url.expose()));

    Ok(())
}

#[test]
fn a_classic_server_never_receives_a_post() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let post = server.mock("POST", Matcher::Any).expect(0).create();
    server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .with_body(CLASSIC_PING_OK)
        .create();
    let query_request = server
        .mock("GET", ARTISTS_PATH)
        .match_query(common_query_matchers())
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_body(NAVIDROME_ARTISTS)
        .expect(1)
        .create();

    let client = SubsonicClient::connect(server_url(&server)?, credentials())?;
    client.artists()?;

    post.assert();
    query_request.assert();

    Ok(())
}
