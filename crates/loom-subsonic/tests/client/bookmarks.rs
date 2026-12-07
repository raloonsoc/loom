use std::time::Duration;

use loom_domain::{Bookmark, TrackId};
use loom_subsonic::{ErrorCode, SubsonicClient, SubsonicError};
use mockito::{Matcher, ServerGuard};

use crate::support::{PING_PATH, common_query_matchers, credentials, server_url, token_is_valid};

const CLASSIC_PING_OK: &str = include_str!("../fixtures/subsonic_classic_ping_ok.json");
const NAVIDROME_BOOKMARKS: &str = include_str!("../fixtures/navidrome_get_bookmarks.json");
const NOT_IMPLEMENTED: &str = r#"{"subsonic-response":{"status":"failed","version":"1.16.1","error":{"code":0,"message":"not implemented"}}}"#;
const BOOKMARKS_PATH: &str = "/rest/getBookmarks";
const CREATE_PATH: &str = "/rest/createBookmark";
const DELETE_PATH: &str = "/rest/deleteBookmark";
const MIX: &str = "mix-1";
const STOPPED_AT: Duration = Duration::from_secs(47 * 60 + 10);
const STOPPED_AT_MILLIS: &str = "2830000";

fn connected(server: &mut ServerGuard) -> Result<SubsonicClient, Box<dyn std::error::Error>> {
    server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .with_body(CLASSIC_PING_OK)
        .create();
    Ok(SubsonicClient::connect(server_url(server)?, credentials())?)
}

#[test]
fn lists_the_saved_bookmarks() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connected(&mut server)?;
    let mock = server
        .mock("GET", BOOKMARKS_PATH)
        .match_query(common_query_matchers())
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_body(NAVIDROME_BOOKMARKS)
        .expect(1)
        .create();

    let bookmarks = client.bookmarks()?;

    mock.assert();
    assert_eq!(
        bookmarks,
        vec![Bookmark {
            track: TrackId::try_from(MIX)?,
            position: STOPPED_AT,
        }]
    );
    Ok(())
}

#[test]
fn saves_a_bookmark_at_the_position_in_milliseconds() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connected(&mut server)?;
    let mock = server
        .mock("GET", CREATE_PATH)
        .match_query(Matcher::AllOf(vec![
            common_query_matchers(),
            Matcher::UrlEncoded("id".into(), MIX.into()),
            Matcher::UrlEncoded("position".into(), STOPPED_AT_MILLIS.into()),
        ]))
        .with_body(CLASSIC_PING_OK)
        .expect(1)
        .create();

    client.save_bookmark(&Bookmark {
        track: TrackId::try_from(MIX)?,
        position: STOPPED_AT,
    })?;

    mock.assert();
    Ok(())
}

#[test]
fn deletes_a_tracks_bookmark() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connected(&mut server)?;
    let mock = server
        .mock("GET", DELETE_PATH)
        .match_query(Matcher::AllOf(vec![
            common_query_matchers(),
            Matcher::UrlEncoded("id".into(), MIX.into()),
        ]))
        .with_body(CLASSIC_PING_OK)
        .expect(1)
        .create();

    client.delete_bookmark(&TrackId::try_from(MIX)?)?;

    mock.assert();
    Ok(())
}

#[test]
fn reports_a_server_without_bookmarks() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connected(&mut server)?;
    server
        .mock("GET", BOOKMARKS_PATH)
        .match_query(common_query_matchers())
        .with_body(NOT_IMPLEMENTED)
        .create();

    let refused = client.bookmarks();

    assert!(matches!(
        refused,
        Err(SubsonicError::Server {
            code: ErrorCode::Generic,
            ..
        })
    ));
    Ok(())
}
