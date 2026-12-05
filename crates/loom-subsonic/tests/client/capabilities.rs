use loom_domain::OpenSubsonicExtension;
use loom_subsonic::SubsonicClient;

use crate::support::{PING_PATH, common_query_matchers, credentials, server_url, token_is_valid};

const EXTENSIONS_PATH: &str = "/rest/getOpenSubsonicExtensions";
const CLASSIC_PING_OK: &str = include_str!("../fixtures/subsonic_classic_ping_ok.json");
const NAVIDROME_PING_OK: &str = include_str!("../fixtures/navidrome_ping_ok.json");
const NAVIDROME_EXTENSIONS: &str =
    include_str!("../fixtures/navidrome_open_subsonic_extensions.json");
const EXTENSIONS_FAILED: &str = include_str!("../fixtures/subsonic_extensions_failed.json");

#[test]
fn classic_server_has_empty_capabilities_without_calling_extensions()
-> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let ping = server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_body(CLASSIC_PING_OK)
        .expect(1)
        .create();
    let extensions = server.mock("GET", EXTENSIONS_PATH).expect(0).create();

    let client = SubsonicClient::connect(server_url(&server)?, credentials())?;

    assert!(client.capabilities().is_empty());
    assert!(
        !client
            .capabilities()
            .supports(OpenSubsonicExtension::SongLyrics)
    );
    ping.assert();
    extensions.assert();

    Ok(())
}

#[test]
fn open_subsonic_server_reports_known_extensions_and_skips_unknown_ones()
-> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let ping = server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_body(NAVIDROME_PING_OK)
        .expect(1)
        .create();
    let extensions = server
        .mock("GET", EXTENSIONS_PATH)
        .match_query(common_query_matchers())
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_body(NAVIDROME_EXTENSIONS)
        .expect(1)
        .create();

    let client = SubsonicClient::connect(server_url(&server)?, credentials())?;

    let capabilities = client.capabilities();
    assert!(!capabilities.is_empty());
    assert!(capabilities.supports(OpenSubsonicExtension::ApiKeyAuthentication));
    assert!(capabilities.supports(OpenSubsonicExtension::FormPost));
    assert!(capabilities.supports(OpenSubsonicExtension::SongLyrics));
    assert!(capabilities.supports(OpenSubsonicExtension::TranscodeOffset));
    assert!(!capabilities.supports(OpenSubsonicExtension::Transcoding));
    ping.assert();
    extensions.assert();

    Ok(())
}

#[test]
fn keeps_the_connection_when_the_extensions_endpoint_fails()
-> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let ping = server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_body(NAVIDROME_PING_OK)
        .expect(1)
        .create();
    let extensions = server
        .mock("GET", EXTENSIONS_PATH)
        .match_query(common_query_matchers())
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_body(EXTENSIONS_FAILED)
        .expect(1)
        .create();

    let client = SubsonicClient::connect(server_url(&server)?, credentials())?;

    assert!(client.capabilities().is_empty());
    ping.assert();
    extensions.assert();

    Ok(())
}
