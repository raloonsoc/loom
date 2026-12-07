use loom_domain::{ScanPermission, ScanStatus};
use loom_subsonic::{SubsonicClient, SubsonicError};
use mockito::{Matcher, ServerGuard};

use crate::support::{PING_PATH, USERNAME, common_query_matchers, credentials, server_url};

const CLASSIC_PING_OK: &str = include_str!("../fixtures/subsonic_classic_ping_ok.json");
const STARTED: &str = include_str!("../fixtures/navidrome_start_scan.json");
const ADMIN: &str = include_str!("../fixtures/navidrome_get_user_admin.json");
const NOT_AUTHORIZED: &str = r#"{"subsonic-response":{"status":"failed","version":"1.16.1","error":{"code":50,"message":"user is not authorized"}}}"#;
const START_PATH: &str = "/rest/startScan";
const USER_PATH: &str = "/rest/getUser";

fn connected(server: &mut ServerGuard) -> Result<SubsonicClient, Box<dyn std::error::Error>> {
    server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .with_body(CLASSIC_PING_OK)
        .create();
    Ok(SubsonicClient::connect(server_url(server)?, credentials())?)
}

#[test]
fn starting_a_scan_reports_it_running() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connected(&mut server)?;
    let mock = server
        .mock("GET", START_PATH)
        .match_query(common_query_matchers())
        .with_body(STARTED)
        .expect(1)
        .create();

    let status = client.start_scan()?;

    mock.assert();
    assert_eq!(status, ScanStatus::Scanning { scanned: 0 });
    Ok(())
}

#[test]
fn asks_for_the_signed_in_users_roles() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connected(&mut server)?;
    let mock = server
        .mock("GET", USER_PATH)
        .match_query(Matcher::AllOf(vec![
            common_query_matchers(),
            Matcher::UrlEncoded("username".into(), USERNAME.into()),
        ]))
        .with_body(ADMIN)
        .expect(1)
        .create();

    let permission = client.scan_permission()?;

    mock.assert();
    assert_eq!(permission, ScanPermission::Allowed);
    Ok(())
}

#[test]
fn reports_a_user_who_may_not_scan() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connected(&mut server)?;
    server
        .mock("GET", START_PATH)
        .match_query(common_query_matchers())
        .with_body(NOT_AUTHORIZED)
        .create();

    let refused = client.start_scan();

    assert!(matches!(refused, Err(SubsonicError::Server { .. })));
    Ok(())
}
