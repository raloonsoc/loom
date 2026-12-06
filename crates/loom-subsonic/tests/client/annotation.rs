use loom_domain::{AlbumId, Favorite, TrackId};
use loom_subsonic::{StarTarget, SubsonicClient, SubsonicError};
use mockito::{Matcher, Mock, ServerGuard};

use crate::support::{PING_PATH, common_query_matchers, credentials, server_url, token_is_valid};

const STAR_PATH: &str = "/rest/star";
const UNSTAR_PATH: &str = "/rest/unstar";
const STARRED_PATH: &str = "/rest/getStarred2";
const NAVIDROME_STARRED: &str = include_str!("../fixtures/navidrome_get_starred2.json");
const TRACK: &str = "tr-all-i-want";
const ALBUM: &str = "al-blue";
const CLASSIC_PING_OK: &str = include_str!("../fixtures/subsonic_classic_ping_ok.json");
const UNKNOWN_ERROR: &str = include_str!("../fixtures/navidrome_unknown_error_code.json");

fn connected(server: &mut ServerGuard) -> Result<SubsonicClient, Box<dyn std::error::Error>> {
    server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .with_body(CLASSIC_PING_OK)
        .create();
    Ok(SubsonicClient::connect(server_url(server)?, credentials())?)
}

fn annotation(server: &mut ServerGuard, path: &str, param: &str, id: &str, body: &str) -> Mock {
    server
        .mock("GET", path)
        .match_query(Matcher::AllOf(vec![
            common_query_matchers(),
            Matcher::UrlEncoded(param.into(), id.into()),
        ]))
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_body(body)
        .expect(1)
        .create()
}

#[test]
fn starring_a_track_sends_its_id() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connected(&mut server)?;
    let star = annotation(&mut server, STAR_PATH, "id", TRACK, CLASSIC_PING_OK);

    client.set_favorite(
        &StarTarget::Track(TrackId::try_from(TRACK)?),
        Favorite::Starred,
    )?;

    star.assert();
    Ok(())
}

#[test]
fn unstarring_an_album_sends_its_album_id() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connected(&mut server)?;
    let unstar = annotation(&mut server, UNSTAR_PATH, "albumId", ALBUM, CLASSIC_PING_OK);

    client.set_favorite(
        &StarTarget::Album(AlbumId::try_from(ALBUM)?),
        Favorite::Unstarred,
    )?;

    unstar.assert();
    Ok(())
}

#[test]
fn a_rejected_star_reports_the_server_error() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connected(&mut server)?;
    let star = annotation(&mut server, STAR_PATH, "id", TRACK, UNKNOWN_ERROR);

    let result = client.set_favorite(
        &StarTarget::Track(TrackId::try_from(TRACK)?),
        Favorite::Starred,
    );

    star.assert();
    assert!(
        matches!(result, Err(SubsonicError::Server { .. })),
        "{result:?}"
    );
    Ok(())
}

#[test]
fn starred_lists_every_starred_item() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connected(&mut server)?;
    let starred = server
        .mock("GET", STARRED_PATH)
        .match_query(common_query_matchers())
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_body(NAVIDROME_STARRED)
        .expect(1)
        .create();

    let items = client.starred()?;

    starred.assert();
    assert_eq!(
        (items.artists.len(), items.albums.len(), items.tracks.len()),
        (1, 1, 1)
    );
    Ok(())
}
