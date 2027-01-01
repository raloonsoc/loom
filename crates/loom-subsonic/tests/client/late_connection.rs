use std::thread;
use std::time::Duration;

use loom_domain::OpenSubsonicExtension;
use loom_subsonic::{ErrorCode, SubsonicClient, SubsonicError};
use mockito::ServerGuard;

use crate::support::{PING_PATH, common_query_matchers, credentials, server_url, token_is_valid};

type Failure = Box<dyn std::error::Error>;

const AT_ONCE: usize = 4;
const SLOW_ANSWER: Duration = Duration::from_millis(200);
const EXTENSIONS_PATH: &str = "/rest/getOpenSubsonicExtensions";
const PLAYLISTS_PATH: &str = "/rest/getPlaylists";
const PING_OK: &str = include_str!("../fixtures/navidrome_ping_ok.json");
const EXTENSIONS: &str = include_str!("../fixtures/navidrome_open_subsonic_extensions.json");
const PLAYLISTS: &str = include_str!("../fixtures/navidrome_get_playlists.json");
const WRONG_CREDENTIALS: &str = include_str!("../fixtures/navidrome_wrong_credentials.json");
const TOKEN_NOT_SUPPORTED: &str =
    include_str!("../fixtures/airsonic_token_authentication_not_supported.json");
const CLASSIC_PING_OK: &str = include_str!("../fixtures/subsonic_classic_ping_ok.json");

fn answer(server: &mut ServerGuard, path: &str, body: &str, times: usize) -> mockito::Mock {
    server
        .mock("GET", path)
        .match_query(common_query_matchers())
        .with_body(body)
        .expect(times)
        .create()
}

#[test]
fn nothing_is_asked_until_the_connection_is_needed() -> Result<(), Failure> {
    let mut server = mockito::Server::new();
    let ping = answer(&mut server, PING_PATH, PING_OK, 1);
    let extensions = answer(&mut server, EXTENSIONS_PATH, EXTENSIONS, 1);

    let client = SubsonicClient::unconnected(server_url(&server)?, credentials());
    assert!(!ping.matched());

    client.reach()?;
    client.reach()?;

    ping.assert();
    extensions.assert();
    assert!(
        client
            .capabilities()
            .supports(OpenSubsonicExtension::SongLyrics)
    );
    Ok(())
}

#[test]
fn a_request_connects_by_itself() -> Result<(), Failure> {
    let mut server = mockito::Server::new();
    let refused = server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_body(TOKEN_NOT_SUPPORTED)
        .expect(1)
        .create();
    let accepted = server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .match_request(|request| !token_is_valid(request.path_and_query()))
        .with_body(CLASSIC_PING_OK)
        .expect(1)
        .create();
    let playlists = server
        .mock("GET", PLAYLISTS_PATH)
        .match_query(common_query_matchers())
        .match_request(|request| !token_is_valid(request.path_and_query()))
        .with_body(PLAYLISTS)
        .expect(2)
        .create();

    let client = SubsonicClient::unconnected(server_url(&server)?, credentials());
    client.playlists()?;
    client.playlists()?;

    refused.assert();
    accepted.assert();
    playlists.assert();
    Ok(())
}

#[test]
fn a_failed_connection_is_tried_again() -> Result<(), Failure> {
    let mut server = mockito::Server::new();
    let refused = answer(&mut server, PING_PATH, WRONG_CREDENTIALS, 1);
    let client = SubsonicClient::unconnected(server_url(&server)?, credentials());

    assert!(matches!(
        client.reach(),
        Err(SubsonicError::Server {
            code: ErrorCode::WrongCredentials,
            ..
        })
    ));
    refused.assert();
    refused.remove();
    answer(&mut server, PING_PATH, CLASSIC_PING_OK, 1);

    assert!(client.reach().is_ok());
    Ok(())
}

#[test]
fn requests_made_at_once_share_one_connection() -> Result<(), Failure> {
    let mut server = mockito::Server::new();
    let ping = server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .with_chunked_body(|body| {
            thread::sleep(SLOW_ANSWER);
            body.write_all(CLASSIC_PING_OK.as_bytes())
        })
        .expect(1)
        .create();
    answer(&mut server, PLAYLISTS_PATH, PLAYLISTS, AT_ONCE);
    let client = SubsonicClient::unconnected(server_url(&server)?, credentials());

    let answered = thread::scope(|scope| {
        let requests: Vec<_> = (0..AT_ONCE)
            .map(|_| scope.spawn(|| client.playlists().is_ok()))
            .collect();
        requests
            .into_iter()
            .filter_map(|request| request.join().ok())
            .filter(|answered| *answered)
            .count()
    });

    assert_eq!(answered, AT_ONCE);
    ping.assert();
    Ok(())
}

#[test]
fn requests_waiting_for_a_failed_connection_do_not_try_it_one_after_another() -> Result<(), Failure>
{
    let mut server = mockito::Server::new();
    let ping = server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .with_chunked_body(|body| {
            thread::sleep(SLOW_ANSWER);
            body.write_all(WRONG_CREDENTIALS.as_bytes())
        })
        .expect(1)
        .create();
    let client = SubsonicClient::unconnected(server_url(&server)?, credentials());

    thread::scope(|scope| {
        for _ in 0..AT_ONCE {
            scope.spawn(|| assert!(client.playlists().is_err()));
        }
    });

    ping.assert();
    Ok(())
}
