use loom_subsonic::{ErrorCode, SubsonicClient, SubsonicError};
use mockito::ServerGuard;

use crate::support::{PING_PATH, common_query_matchers, credentials, server_url, token_is_valid};

const CLASSIC_PING_OK: &str = include_str!("../fixtures/subsonic_classic_ping_ok.json");
const NAVIDROME_STATIONS: &str =
    include_str!("../fixtures/navidrome_get_internet_radio_stations.json");
const NOT_AUTHORIZED: &str = r#"{"subsonic-response":{"status":"failed","version":"1.16.1","error":{"code":50,"message":"user is not authorized"}}}"#;
const STATIONS_PATH: &str = "/rest/getInternetRadioStations";
const PLAYABLE_STATIONS: usize = 2;

fn connected(server: &mut ServerGuard) -> Result<SubsonicClient, Box<dyn std::error::Error>> {
    server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .with_body(CLASSIC_PING_OK)
        .create();
    Ok(SubsonicClient::connect(server_url(server)?, credentials())?)
}

#[test]
fn lists_the_playable_radio_stations() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connected(&mut server)?;
    let stations_mock = server
        .mock("GET", STATIONS_PATH)
        .match_query(common_query_matchers())
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_body(NAVIDROME_STATIONS)
        .expect(1)
        .create();

    let stations = client.radio_stations()?;

    stations_mock.assert();
    assert_eq!(stations.len(), PLAYABLE_STATIONS);
    Ok(())
}

#[test]
fn reports_a_server_that_refuses_radio() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connected(&mut server)?;
    server
        .mock("GET", STATIONS_PATH)
        .match_query(common_query_matchers())
        .with_body(NOT_AUTHORIZED)
        .create();

    let refused = client.radio_stations();

    assert!(matches!(
        refused,
        Err(SubsonicError::Server {
            code: ErrorCode::NotAuthorized,
            ..
        })
    ));
    Ok(())
}
