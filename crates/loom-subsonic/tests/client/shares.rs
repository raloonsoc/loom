use loom_domain::{AlbumId, ShareTarget};
use loom_subsonic::{SubsonicClient, SubsonicError};
use mockito::{Matcher, ServerGuard};

use crate::support::{PING_PATH, common_query_matchers, credentials, server_url, token_is_valid};

const CLASSIC_PING_OK: &str = include_str!("../fixtures/subsonic_classic_ping_ok.json");
const NAVIDROME_SHARES: &str = include_str!("../fixtures/navidrome_get_shares.json");
const NAVIDROME_CREATED: &str = include_str!("../fixtures/navidrome_create_share.json");
const SHARING_DISABLED: &str = r#"{"subsonic-response":{"status":"failed","version":"1.16.1","error":{"code":0,"message":"sharing is disabled"}}}"#;
const SHARES_PATH: &str = "/rest/getShares";
const CREATE_PATH: &str = "/rest/createShare";
const ALBUM: &str = "al-blue";
const CREATED_URL: &str = "https://music.example.com/share/sh-new";

fn connected(server: &mut ServerGuard) -> Result<SubsonicClient, Box<dyn std::error::Error>> {
    server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .with_body(CLASSIC_PING_OK)
        .create();
    Ok(SubsonicClient::connect(server_url(server)?, credentials())?)
}

#[test]
fn lists_the_existing_shares() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connected(&mut server)?;
    let mock = server
        .mock("GET", SHARES_PATH)
        .match_query(common_query_matchers())
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_body(NAVIDROME_SHARES)
        .expect(1)
        .create();

    let shares = client.shares()?;

    mock.assert();
    assert_eq!(shares.len(), 1);
    Ok(())
}

#[test]
fn shares_an_album_by_its_id() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connected(&mut server)?;
    let mock = server
        .mock("GET", CREATE_PATH)
        .match_query(Matcher::AllOf(vec![
            common_query_matchers(),
            Matcher::UrlEncoded("id".into(), ALBUM.into()),
        ]))
        .with_body(NAVIDROME_CREATED)
        .expect(1)
        .create();

    let share = client.create_share(&ShareTarget::Album(AlbumId::try_from(ALBUM)?))?;

    mock.assert();
    assert_eq!(share.map(|share| share.url), Some(CREATED_URL.to_owned()));
    Ok(())
}

#[test]
fn reports_a_server_with_sharing_turned_off() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connected(&mut server)?;
    server
        .mock("GET", SHARES_PATH)
        .match_query(common_query_matchers())
        .with_body(SHARING_DISABLED)
        .create();

    let refused = client.shares();

    assert!(matches!(refused, Err(SubsonicError::Server { .. })));
    Ok(())
}
