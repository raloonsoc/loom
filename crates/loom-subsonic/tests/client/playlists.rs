use loom_domain::PlaylistId;
use loom_subsonic::SubsonicClient;
use mockito::{Matcher, ServerGuard};

use crate::support::{PING_PATH, common_query_matchers, credentials, server_url, token_is_valid};

const PLAYLISTS_PATH: &str = "/rest/getPlaylists";
const PLAYLIST_PATH: &str = "/rest/getPlaylist";
const PLAYLIST: &str = "pl-night-drive";
const CLASSIC_PING_OK: &str = include_str!("../fixtures/subsonic_classic_ping_ok.json");
const NAVIDROME_PLAYLISTS: &str = include_str!("../fixtures/navidrome_get_playlists.json");
const NAVIDROME_PLAYLIST: &str =
    include_str!("../fixtures/navidrome_get_playlist_with_repeat.json");

pub(crate) fn connected(
    server: &mut ServerGuard,
) -> Result<SubsonicClient, Box<dyn std::error::Error>> {
    server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .with_body(CLASSIC_PING_OK)
        .create();
    Ok(SubsonicClient::connect(server_url(server)?, credentials())?)
}

#[test]
fn lists_the_user_playlists() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connected(&mut server)?;
    let playlists = server
        .mock("GET", PLAYLISTS_PATH)
        .match_query(common_query_matchers())
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_body(NAVIDROME_PLAYLISTS)
        .expect(1)
        .create();

    let names = client
        .playlists()?
        .into_iter()
        .map(|playlist| playlist.name)
        .collect::<Vec<_>>();

    playlists.assert();
    assert_eq!(names, vec!["Night drive", "Deep focus"]);
    Ok(())
}

#[test]
fn fetches_a_playlist_by_id_with_its_entries() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connected(&mut server)?;
    let playlist = server
        .mock("GET", PLAYLIST_PATH)
        .match_query(Matcher::AllOf(vec![
            common_query_matchers(),
            Matcher::UrlEncoded("id".into(), PLAYLIST.into()),
        ]))
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_body(NAVIDROME_PLAYLIST)
        .expect(1)
        .create();

    let detail = client.playlist(&PlaylistId::try_from(PLAYLIST)?)?;

    playlist.assert();
    assert_eq!(detail.tracks.len(), 3);
    Ok(())
}
